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
    AdaptiveTrigger, Border, ContentPresenter, Control, ControlTemplate, DataTemplate,
    DataTemplateSelector, DataTemplateSelectorOverrides, ItemCollection, ItemsControl,
    ItemsPresenter, Panel, TemplateContext, TemplateFactory, TextBlock, UIElement,
    UIElementCollection, UserControl, VisualState, VisualStateGroup, VisualStateManager,
};
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_CONTENTCONTROL_CONTENT, PROP_CONTENTCONTROL_CONTENTTEMPLATE,
    PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR, PROP_FRAMEWORKELEMENT_DATACONTEXT,
    PROP_FRAMEWORKELEMENT_RESOURCES, PROP_TEXTBLOCK_TEXT, TYPE_BORDER, TYPE_CONTENTCONTROL,
    TYPE_CONTENTPRESENTER, TYPE_DATATEMPLATESELECTOR, TYPE_DEPENDENCYOBJECT, TYPE_TEXTBLOCK,
    TYPE_USERCONTROL,
};
use uno_props::{ClassVTable, DependencyObject, SolidColorBrush, Value};
use uno_styling::{ResourceDictionary, ResourceKey};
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
            container.get_value(data_context()),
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

// ---------------------------------------------------------------------------------------------
// DataTemplateSelector, implicit DataTemplateKey and the ContentPresenter content path.
// ---------------------------------------------------------------------------------------------

/// A recipe whose root is a TextBlock showing the label in its context.
fn labelled(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let label = cx
        .ctx()
        .and_then(|ctx| ctx.downcast_ref::<&'static str>())
        .copied()
        .unwrap_or("");
    let text_block = TextBlock::create();
    TextBlock::set_text(&text_block, text(label)).expect("Text");
    text_block
}

fn labelled_template(label: &'static str) -> Strong<DependencyObject> {
    DataTemplate::create(TemplateFactory::with_context(labelled, Rc::new(label)))
}

/// `<DataTemplate><Border/></DataTemplate>`.
fn plain_border(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    Border::create()
}

/// The two templates a by-kind selector chooses from.
struct ByKind {
    strings: Strong<DependencyObject>,
    others: Strong<DependencyObject>,
}

fn select_by_kind(
    selector: &DependencyObject,
    item: &Value,
    _container: Option<&DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    let ctx = DataTemplateSelector::ctx(selector)?;
    let templates = ctx.downcast_ref::<ByKind>()?;
    Some(match item {
        Value::Str(_) => templates.strings.clone(),
        _ => templates.others.clone(),
    })
}

static BY_KIND_OVERRIDES: DataTemplateSelectorOverrides = DataTemplateSelectorOverrides {
    select_template_core: Some(select_by_kind),
    select_template_for_item_core: None,
};

static BY_KIND_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DATATEMPLATESELECTOR),
    base: Some(DataTemplateSelector::class_vtable()),
    overrides: Some(&BY_KIND_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn by_kind_selector(strings: Strong<DependencyObject>, others: Strong<DependencyObject>) -> Strong<DependencyObject> {
    DataTemplateSelector::create_derived(
        TypeIndex(TYPE_DATATEMPLATESELECTOR),
        &BY_KIND_VTABLE,
        Some(Rc::new(ByKind { strings, others })),
    )
}

#[test]
fn selector_chooses_per_type_in_one_items_control() {
    let root = TestRoot::new(window(), 1.0);
    let control = ItemsControl::create();
    let selector = by_kind_selector(
        labelled_template("string item"),
        DataTemplate::create(TemplateFactory::new(plain_border)),
    );
    ItemsControl::set_item_template_selector(&control, Some(&selector)).expect("selector");
    ItemsControl::set_items_source(&control, Value::Object(source(&[text("a"), Value::I32(1), text("b")])))
        .expect("ItemsSource");
    root.set_content(&control);
    root.layout().expect("layout");

    let kinds: Vec<_> = children_of(&panel_of(&control))
        .iter()
        .map(|container| ContentPresenter::child(container).expect("realised").type_index())
        .collect();
    assert_eq!(
        kinds,
        vec![TypeIndex(TYPE_TEXTBLOCK), TypeIndex(TYPE_BORDER), TypeIndex(TYPE_TEXTBLOCK)],
        "each item gets the template its kind selects"
    );
}

thread_local! {
    static COUNTER: Cell<u32> = const { Cell::new(0) };
}

/// A fresh view-model type and an instance of it (the implicit key is the item's type).
fn view_model_instance(prefix: &str) -> (TypeIndex, Strong<DependencyObject>) {
    let n = COUNTER.with(|c| {
        let value = c.get();
        c.set(value + 1);
        value
    });
    let type_index = register_type(
        &format!("Uno.Element.DataTemplateTests.{prefix}.{n}"),
        TypeIndex(TYPE_DEPENDENCYOBJECT),
    )
    .expect("type");
    (type_index, uno_element::activate_type(type_index).expect("instance"))
}

/// A Border whose `Resources` map `type_index` to `template` (an implicit DataTemplateKey).
fn host_with_implicit(type_index: TypeIndex, template: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let resources = ResourceDictionary::create();
    ResourceDictionary::insert(&resources, ResourceKey::type_key(type_index), Value::Object(template.clone()));
    let host = Border::create();
    host.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES), Value::Object(resources))
        .expect("Resources");
    host
}

fn realised_text(presenter: &DependencyObject) -> Value {
    TextBlock::text(&ContentPresenter::child(presenter).expect("realised child"))
}

#[test]
fn implicit_key_fallback_realises_content_by_its_type() {
    let (type_index, item) = view_model_instance("Implicit");
    let host = host_with_implicit(type_index, &labelled_template("implicit"));
    let presenter = ContentPresenter::create();
    Border::set_child(&host, Some(&presenter)).expect("Child");
    ContentPresenter::set_content(&presenter, Value::Object(item.clone())).expect("Content");
    assert_eq!(realised_text(&presenter), text("implicit"));

    // Another type has no implicit template: the default text path (the type name) applies.
    let (_, other) = view_model_instance("NoTemplate");
    ContentPresenter::set_content(&presenter, Value::Object(other)).expect("Content");
    assert!(ContentPresenter::has_generated_text_block(&presenter));

    // In an ItemsControl with no ItemTemplate, items of the type realise the implicit template.
    let root = TestRoot::new(window(), 1.0);
    let items_host = host_with_implicit(type_index, &labelled_template("implicit item"));
    let control = ItemsControl::create();
    ItemsControl::set_items_source(&control, Value::Object(source(&[Value::Object(item)])))
        .expect("ItemsSource");
    Border::set_child(&items_host, Some(&control)).expect("Child");
    root.set_content(&items_host);
    root.layout().expect("layout");
    let containers = children_of(&panel_of(&control));
    assert_eq!(realised_text(&containers[0]), text("implicit item"));
}

#[test]
fn precedence_order_explicit_then_selector_then_implicit_key() {
    let (type_index, item) = view_model_instance("Precedence");
    let host = host_with_implicit(type_index, &labelled_template("implicit"));
    let presenter = ContentPresenter::create();
    Border::set_child(&host, Some(&presenter)).expect("Child");
    ContentPresenter::set_content(&presenter, Value::Object(item)).expect("Content");
    assert_eq!(realised_text(&presenter), text("implicit"), "implicit key alone");

    let selector = by_kind_selector(labelled_template("unused"), labelled_template("selector"));
    ContentPresenter::set_content_template_selector(&presenter, Some(&selector)).expect("selector");
    assert_eq!(realised_text(&presenter), text("selector"), "selector > implicit key");

    ContentPresenter::set_content_template(&presenter, Some(&labelled_template("explicit")))
        .expect("ContentTemplate");
    assert_eq!(realised_text(&presenter), text("explicit"), "explicit > selector");

    ContentPresenter::set_content_template(&presenter, None).expect("clear template");
    assert_eq!(realised_text(&presenter), text("selector"));
    ContentPresenter::set_content_template_selector(&presenter, None).expect("clear selector");
    assert_eq!(realised_text(&presenter), text("implicit"));
}

#[test]
fn content_template_root_has_content_data_context_and_presenter_templated_parent() {
    let presenter = ContentPresenter::create();
    ContentPresenter::set_content_template(
        &presenter,
        Some(&DataTemplate::create(TemplateFactory::new(name_card))),
    )
    .expect("ContentTemplate");
    let item = named("Ada");
    ContentPresenter::set_content(&presenter, item.clone()).expect("Content");
    let realised = ContentPresenter::child(&presenter).expect("realised");
    assert_eq!(realised.get_value(data_context()), item, "the root inherits the content");
    assert!(
        uno_props::namescope::templated_parent(&realised).is_some_and(|p| p.ptr_eq(&presenter)),
        "the realised root's TemplatedParent is the presenter"
    );
    assert_eq!(card_text(&presenter), text("Ada"));

    // Same template, new content: the realised tree stays and follows the DataContext.
    ContentPresenter::set_content(&presenter, named("Grace")).expect("Content");
    assert!(ContentPresenter::child(&presenter).is_some_and(|r| r.ptr_eq(&realised)));
    assert_eq!(card_text(&presenter), text("Grace"));
}

fn data_context() -> PropertyIndex {
    PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT)
}

// Given_DataTemplateSelector ------------------------------------------------------------------

/// Uno's base `SelectTemplateCore(item, null)` throws; WinUI's returns null (D-02, WinUI wins):
/// the port asserts the WinUI result.
#[test]
fn when_base_container_is_null() {
    let sut = DataTemplateSelector::create();
    assert!(DataTemplateSelector::select_template(&sut, &Value::I32(0), None).is_none());
    assert!(DataTemplateSelector::select_template_for_item(&sut, &Value::I32(0)).is_none());
}

fn select_nothing(
    _selector: &DependencyObject,
    _item: &Value,
    _container: Option<&DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    None
}

static CUSTOM_OVERRIDES: DataTemplateSelectorOverrides = DataTemplateSelectorOverrides {
    select_template_core: Some(select_nothing),
    select_template_for_item_core: None,
};

static CUSTOM_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DATATEMPLATESELECTOR),
    base: Some(DataTemplateSelector::class_vtable()),
    overrides: Some(&CUSTOM_OVERRIDES),
    ..ClassVTable::EMPTY
};

#[test]
fn when_custom_container_is_null() {
    let sut = DataTemplateSelector::create_derived(TypeIndex(TYPE_DATATEMPLATESELECTOR), &CUSTOM_VTABLE, None);
    assert!(DataTemplateSelector::select_template(&sut, &Value::I32(0), None).is_none());
}

// Given_ContentPresenter ----------------------------------------------------------------------

thread_local! {
    static DATA_CONTEXT_CHANGES: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn count_data_context_change(
    _ctx: *mut c_void,
    _sender: *const DependencyObject,
    _change: *const uno_props::PropertyChange,
) {
    DATA_CONTEXT_CHANGES.with(|count| count.set(count.get() + 1));
}

#[test]
fn when_binding_and_data_context_same_as_content() {
    DATA_CONTEXT_CHANGES.with(|count| count.set(0));
    let sut = ContentPresenter::create();
    sut.register_property_changed_callback(data_context(), count_data_context_change, std::ptr::null_mut());
    let object = named("object");
    sut.set_value(data_context(), object.clone()).expect("DataContext");
    ContentPresenter::set_content(&sut, object).expect("Content");
    let root = TestRoot::new(window(), 1.0);
    root.set_content(&sut);
    root.layout().expect("layout");
    assert_eq!(
        DATA_CONTEXT_CHANGES.with(Cell::get),
        1,
        "the DataContext is not reset when the content is the same object"
    );
}

#[test]
fn when_content_unset_release() {
    let root = TestRoot::new(window(), 1.0);
    let sut = ContentPresenter::create();
    root.set_content(&sut);
    let (_, object) = view_model_instance("Released");
    let weak = object.downgrade();
    ContentPresenter::set_content(&sut, Value::Object(object)).expect("Content");
    assert_eq!(sut.get_value(data_context()), Value::Object(weak.upgrade().expect("alive")));

    ContentPresenter::set_content(&sut, Value::Null).expect("Content");
    root.layout().expect("layout");
    assert!(weak.upgrade().is_none(), "the content is released with its DataContext");
}

/// The test ContentControl template: `<ControlTemplate><ContentPresenter/></ControlTemplate>`.
fn bare_presenter(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    ContentPresenter::create()
}

fn bare_presenter_template() -> Strong<DependencyObject> {
    ControlTemplate::create_for_target(TypeIndex(TYPE_CONTENTCONTROL), TemplateFactory::new(bare_presenter))
}

/// A view-model whose `Foo` raises change notifications (`PresenterModel`).
struct Notifying {
    foo: RefCell<Value>,
    observers: RefCell<Vec<(u64, PropertyChangeFn, usize)>>,
}

impl BindableObject for Notifying {
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
        Ok((name == "Foo").then(|| self.foo.borrow().clone()))
    }

    fn set(&self, _name: &str, _value: Value) -> Result<(), SourceError> {
        Err(SourceError::Unsupported)
    }

    fn subscribe(&self, _name: &str, callback: PropertyChangeFn, ctx: *mut c_void) -> u64 {
        let token = self.observers.borrow().len() as u64 + 1;
        self.observers.borrow_mut().push((token, callback, ctx.addr()));
        token
    }

    fn unsubscribe(&self, _name: &str, token: u64) {
        self.observers.borrow_mut().retain(|(t, _, _)| *t != token);
    }
}

impl Notifying {
    fn set_foo(&self, value: Value) {
        *self.foo.borrow_mut() = value;
        let observers = self.observers.borrow().clone();
        for (_, callback, ctx) in observers {
            callback(std::ptr::without_provenance_mut(ctx));
        }
    }
}

#[test]
fn when_binding_data_context_set_after_first_measure() {
    let parent = uno_element::ContentControl::create();
    Control::set_template(&parent, Some(&bare_presenter_template())).expect("Template");
    uno_binding::set_binding(
        &parent,
        PropertyIndex(PROP_CONTENTCONTROL_CONTENT),
        &uno_binding::Binding::with_path("Foo"),
    );
    let grid = uno_element::Grid::create();
    let children = Panel::children(&grid).expect("children");
    UIElementCollection::append(&children, Value::Object(parent.clone())).expect("append");
    UIElement::measure(&grid, SizeF { width: 200.0, height: 200.0 });
    let sut = Control::template_root(&parent).expect("presenter");

    let model = Rc::new(Notifying {
        foo: RefCell::new(text("first")),
        observers: RefCell::new(Vec::new()),
    });
    grid.set_value(data_context(), Value::Object(ExternalObjectReference::wrap(model.clone())))
        .expect("DataContext");
    let root = TestRoot::new(window(), 1.0);
    root.set_content(&grid);
    root.layout().expect("layout");
    assert_eq!(ContentPresenter::content(&sut), text("first"));

    model.set_foo(text("second"));
    assert_eq!(ContentPresenter::content(&sut), text("second"));
}

/// `<ContentControl ContentTemplateSelector=...>`'s selector: Red/Green by the item's `IsRed`.
struct RedGreen {
    red: Strong<DependencyObject>,
    green: Strong<DependencyObject>,
}

fn select_red_green(
    selector: &DependencyObject,
    item: &Value,
    _container: Option<&DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    let ctx = DataTemplateSelector::ctx(selector)?;
    let templates = ctx.downcast_ref::<RedGreen>()?;
    let is_red = match item {
        Value::Object(object) => ExternalObjectReference::target(object)
            .and_then(|model| model.get("IsRed").ok().flatten())
            .is_none_or(|value| value == Value::Bool(true)),
        _ => true,
    };
    Some(if is_red { templates.red.clone() } else { templates.green.clone() })
}

static RED_GREEN_OVERRIDES: DataTemplateSelectorOverrides = DataTemplateSelectorOverrides {
    select_template_core: Some(select_red_green),
    select_template_for_item_core: None,
};

static RED_GREEN_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_DATATEMPLATESELECTOR),
    base: Some(DataTemplateSelector::class_vtable()),
    overrides: Some(&RED_GREEN_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `<Border Background=color><TextBlock Text=label or {Binding Text}/></Border>`; the context
/// is `(color, Some(fixed text))`.
fn coloured_card(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let (color, fixed) = cx
        .ctx()
        .and_then(|ctx| ctx.downcast_ref::<(&'static str, Option<&'static str>)>())
        .copied()
        .unwrap_or(("Transparent", None));
    let text_block = TextBlock::create();
    match fixed {
        Some(label) => TextBlock::set_text(&text_block, text(label)).expect("Text"),
        None => {
            uno_binding::set_binding(
                &text_block,
                PropertyIndex(PROP_TEXTBLOCK_TEXT),
                &uno_binding::Binding::with_path("Text"),
            );
        }
    }
    let border = Border::create();
    border
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(SolidColorBrush::from_string(color).expect("brush")),
        )
        .expect("Background");
    Border::set_child(&border, Some(&text_block)).expect("Child");
    border
}

fn coloured(color: &'static str, fixed: Option<&'static str>) -> Strong<DependencyObject> {
    DataTemplate::create(TemplateFactory::with_context(coloured_card, Rc::new((color, fixed))))
}

fn background_of(border: &DependencyObject) -> Option<uno_types::Color> {
    match border.get_value(PropertyIndex(PROP_BORDER_BACKGROUND)) {
        Value::Object(brush) => SolidColorBrush::color(&brush),
        _ => None,
    }
}

#[test]
fn when_inside_content_control_template() {
    let cc_with_selector_and_content = uno_element::ContentControl::create();
    let selector = DataTemplateSelector::create_derived(
        TypeIndex(TYPE_DATATEMPLATESELECTOR),
        &RED_GREEN_VTABLE,
        Some(Rc::new(RedGreen {
            red: coloured("LightPink", None),
            green: coloured("LightGreen", None),
        })),
    );
    cc_with_selector_and_content
        .set_value(
            PropertyIndex(PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR),
            Value::Object(selector),
        )
        .expect("selector");
    uno_element::ContentControl::set_content(
        &cc_with_selector_and_content,
        Model::value(&[("Text", text("Item 1")), ("IsRed", Value::Bool(false))]),
    )
    .expect("Content");

    let cc_with_content_template = uno_element::ContentControl::create();
    cc_with_content_template
        .set_value(
            PropertyIndex(PROP_CONTENTCONTROL_CONTENTTEMPLATE),
            Value::Object(coloured("LightPink", Some("Item 2"))),
        )
        .expect("ContentTemplate");

    let cc_with_content_template_and_content = uno_element::ContentControl::create();
    cc_with_content_template_and_content
        .set_value(
            PropertyIndex(PROP_CONTENTCONTROL_CONTENTTEMPLATE),
            Value::Object(coloured("LightGreen", None)),
        )
        .expect("ContentTemplate");
    uno_element::ContentControl::set_content(
        &cc_with_content_template_and_content,
        Model::value(&[("Text", text("Item 3")), ("IsRed", Value::Bool(true))]),
    )
    .expect("Content");

    let cc_with_content = uno_element::ContentControl::create();
    uno_element::ContentControl::set_content(&cc_with_content, text("Item 4")).expect("Content");

    let panel = uno_element::StackPanel::create();
    let children = Panel::children(&panel).expect("children");
    for cc in [
        &cc_with_selector_and_content,
        &cc_with_content_template,
        &cc_with_content_template_and_content,
        &cc_with_content,
    ] {
        Control::set_template(cc, Some(&bare_presenter_template())).expect("Template");
        UIElementCollection::append(&children, Value::Object(cc.clone())).expect("append");
    }
    let root = TestRoot::new(window(), 1.0);
    root.set_content(&panel);
    root.layout().expect("layout");

    let card = |cc: &Strong<DependencyObject>| {
        let presenter = Control::template_root(cc).expect("presenter");
        let border = ContentPresenter::child(&presenter).expect("border");
        let text_block = Border::child(&border).expect("TextBlock");
        (background_of(&border), TextBlock::text(&text_block))
    };
    let green = SolidColorBrush::color(&SolidColorBrush::from_string("LightGreen").unwrap());
    let pink = SolidColorBrush::color(&SolidColorBrush::from_string("LightPink").unwrap());
    assert_eq!(card(&cc_with_selector_and_content), (green, text("Item 1")));
    assert_eq!(card(&cc_with_content_template), (pink, text("Item 2")));
    assert_eq!(card(&cc_with_content_template_and_content), (green, text("Item 3")));
    let presenter4 = Control::template_root(&cc_with_content).expect("presenter");
    assert_eq!(
        TextBlock::text(&ContentPresenter::child(&presenter4).expect("TextBlock")),
        text("Item 4")
    );
}

thread_local! {
    static PRESENTER_APPLY_COUNT: Cell<u32> = const { Cell::new(0) };
}

fn count_presenter_apply(_presenter: &Strong<DependencyObject>) {
    PRESENTER_APPLY_COUNT.with(|count| count.set(count.get() + 1));
}

static COUNTING_PRESENTER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CONTENTPRESENTER),
    base: Some(ContentPresenter::class_vtable()),
    on_apply_template: Some(count_presenter_apply),
    ..ClassVTable::EMPTY
};

#[test]
fn when_on_apply_template_called_once_across_measure_and_load() {
    PRESENTER_APPLY_COUNT.with(|count| count.set(0));
    let sut = ContentPresenter::create_derived(TypeIndex(TYPE_CONTENTPRESENTER), &COUNTING_PRESENTER_VTABLE);
    let content = Border::create();
    support::set_f64(&content, uno_meta::tables::PROP_FRAMEWORKELEMENT_WIDTH, 10.0);
    support::set_f64(&content, uno_meta::tables::PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
    ContentPresenter::set_content(&sut, Value::Object(content)).expect("Content");
    UIElement::measure(&sut, SizeF { width: 200.0, height: 200.0 });
    assert_eq!(PRESENTER_APPLY_COUNT.with(Cell::get), 1, "WinUI runs OnApplyTemplate from measure");

    let root = TestRoot::new(window(), 1.0);
    root.set_content(&sut);
    root.layout().expect("layout");
    root.pump();
    assert_eq!(PRESENTER_APPLY_COUNT.with(Cell::get), 1);
}

// Given_VisualStateManager --------------------------------------------------------------------

thread_local! {
    static STATE_ON_FIRST_MEASURE: RefCell<Option<Option<String>>> = const { RefCell::new(None) };
}

/// `MyUserControl`: records the group's current state on its first measure.
fn record_state_on_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    STATE_ON_FIRST_MEASURE.with(|first| {
        let mut first = first.borrow_mut();
        if first.is_none() {
            let groups = VisualStateManager::visual_state_groups(element);
            *first = Some(
                groups
                    .first()
                    .and_then(|group| VisualStateGroup::current_state(group))
                    .and_then(|state| VisualState::name(&state)),
            );
        }
    });
    let base = UserControl::class_vtable()
        .find_measure_override()
        .expect("UserControl measure");
    base(element, available)
}

static MY_USER_CONTROL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_USERCONTROL),
    base: Some(UserControl::class_vtable()),
    measure_override: Some(record_state_on_measure),
    ..ClassVTable::EMPTY
};

/// `new DataTemplate(null, (_, _) => uc)`: the recipe returns the one prepared control.
fn the_user_control(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    cx.ctx()
        .and_then(|ctx| ctx.downcast_ref::<Strong<DependencyObject>>())
        .cloned()
        .expect("the prepared UserControl")
}

#[test]
fn when_state_triggers_evaluated_before_first_layout() {
    STATE_ON_FIRST_MEASURE.with(|first| *first.borrow_mut() = None);
    let uc = Control::create_derived(TypeIndex(TYPE_USERCONTROL), &MY_USER_CONTROL_VTABLE);
    let group = VisualStateGroup::create();
    VisualStateGroup::add_state(&group, &VisualState::create_named("MyVisualState1")).expect("state1");
    let state2 = VisualState::create_named("MyVisualState2");
    let trigger = AdaptiveTrigger::create();
    AdaptiveTrigger::set_min_window_width(&trigger, 1.0).expect("MinWindowWidth");
    VisualState::add_state_trigger(&state2, &trigger);
    VisualStateGroup::add_state(&group, &state2).expect("state2");
    VisualStateManager::set_visual_state_groups(&uc, &[group]).expect("groups");

    let content_control = uno_element::ContentControl::create();
    uno_element::ContentControl::set_content(&content_control, text("0")).expect("Content");
    content_control
        .set_value(
            PropertyIndex(PROP_CONTENTCONTROL_CONTENTTEMPLATE),
            Value::Object(DataTemplate::create(TemplateFactory::with_context(
                the_user_control,
                Rc::new(uc.clone()),
            ))),
        )
        .expect("ContentTemplate");

    let root = TestRoot::new(window(), 1.0);
    root.set_content(&content_control);
    root.layout().expect("layout");
    assert_eq!(
        STATE_ON_FIRST_MEASURE.with(|first| first.borrow().clone()),
        Some(Some("MyVisualState2".to_string()))
    );
}
