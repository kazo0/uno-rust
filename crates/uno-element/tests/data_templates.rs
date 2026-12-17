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
    AdaptiveTrigger, Border, CollectionChange, ContentPresenter, Control, ControlTemplate,
    DataTemplate, DataTemplateSelector, DataTemplateSelectorOverrides, DependencyObjectCollection,
    GroupStyle, ItemCollection, ItemsControl, ItemsControlOverrides, ItemsPanelTemplate,
    ItemsPresenter, Panel, StackPanel, StyleSelector, StyleSelectorOverrides, TemplateContext,
    TemplateFactory, TextBlock, UIElement, UIElementCollection, UserControl, VisualState,
    VisualStateGroup, VisualStateManager,
};
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_PADDING, PROP_CONTENTCONTROL_CONTENT,
    PROP_CONTENTCONTROL_CONTENTTEMPLATE, PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR,
    PROP_CONTENTPRESENTER_CONTENT, PROP_CONTENTPRESENTER_CONTENTTEMPLATE,
    PROP_CONTENTPRESENTER_CONTENTTEMPLATESELECTOR, PROP_CONTROL_FOREGROUND, PROP_CONTROL_TEMPLATE,
    PROP_FRAMEWORKELEMENT_DATACONTEXT, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_RESOURCES, PROP_FRAMEWORKELEMENT_STYLE, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_ITEMSCONTROL_ITEMSSOURCE, PROP_ITEMSPRESENTER_FOOTER, PROP_ITEMSPRESENTER_FOOTERTEMPLATE,
    PROP_ITEMSPRESENTER_HEADER, PROP_ITEMSPRESENTER_HEADERTEMPLATE, PROP_STACKPANEL_ORIENTATION,
    PROP_TEXTBLOCK_FOREGROUND, PROP_TEXTBLOCK_TEXT, PROP_UIELEMENT_OPACITY, TYPE_BORDER,
    TYPE_CONTENTCONTROL, TYPE_CONTENTPRESENTER, TYPE_DATATEMPLATESELECTOR, TYPE_DEPENDENCYOBJECT,
    TYPE_ITEMSCONTROL, TYPE_STACKPANEL, TYPE_STYLESELECTOR, TYPE_TEXTBLOCK, TYPE_USERCONTROL,
};
use uno_props::{BaseSource, ClassVTable, DependencyObject, SolidColorBrush, Value};
use uno_styling::{ResourceDictionary, ResourceKey, Setter, SetterBaseCollection, Style};
use uno_types::{SizeF, Thickness};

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
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_WIDTH, 10.0);
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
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

// ---------------------------------------------------------------------------------------------
// ItemsPanel, ItemContainerStyle and GroupStyle.
// ---------------------------------------------------------------------------------------------

fn realised(control: &Strong<DependencyObject>) -> TestRoot {
    let root = TestRoot::new(window(), 1.0);
    root.set_content(control);
    root.layout().expect("layout");
    root
}

/// Uno's internal `ItemsPanelRoot = panel` setup: one measure realises the default presenter's
/// panel without a window.
fn measured(control: &Strong<DependencyObject>) {
    UIElement::measure(control, SizeF { width: 300.0, height: 300.0 });
}

/// `<ItemsPanelTemplate><StackPanel Orientation="Horizontal"/></ItemsPanelTemplate>`.
fn horizontal_stack(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let panel = StackPanel::create();
    support::set_enum(&panel, PROP_STACKPANEL_ORIENTATION, 1);
    panel
}

fn sized_border(width: f64, height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    border
}

#[test]
fn items_panel_template_hosts_the_containers() {
    let control = ItemsControl::create();
    ItemsControl::set_items_panel(
        &control,
        Some(&ItemsPanelTemplate::create(TemplateFactory::new(horizontal_stack))),
    )
    .expect("ItemsPanel");
    let items = ItemsControl::items(&control);
    let (a, b) = (sized_border(40.0, 30.0), sized_border(40.0, 30.0));
    ItemCollection::append(&items, Value::Object(a.clone()));
    ItemCollection::append(&items, Value::Object(b.clone()));
    let _root = realised(&control);

    let panel = panel_of(&control);
    assert_eq!(panel.type_index(), TypeIndex(TYPE_STACKPANEL));
    assert_eq!(
        panel.get_value(PropertyIndex(PROP_STACKPANEL_ORIENTATION)),
        Value::Enum(1),
        "the ItemsPanelTemplate's panel, not the default"
    );
    assert!(uno_props::namescope::templated_parent(&panel).is_some_and(|p| p.ptr_eq(&control)));
    assert_eq!(children_of(&panel).len(), 2);
    assert_eq!(support::arranged_rect(&b).x, 40.0, "laid out horizontally");
    assert!(panel.parent().is_some_and(|parent| {
        ItemsControl::items_presenter(&control).is_some_and(|presenter| presenter.ptr_eq(&parent))
    }));
}

#[test]
fn items_panel_default_is_a_vertical_stack_panel() {
    let control = ItemsControl::create();
    let _root = realised(&control);
    let panel = panel_of(&control);
    assert_eq!(panel.type_index(), TypeIndex(TYPE_STACKPANEL));
    assert_eq!(panel.get_value(PropertyIndex(PROP_STACKPANEL_ORIENTATION)), Value::Enum(0));
}

#[test]
fn items_panel_change_moves_the_containers_to_the_new_panel() {
    let control = ItemsControl::create();
    ItemsControl::set_items_source(&control, Value::Object(source(&[text("a"), text("b")])))
        .expect("ItemsSource");
    let root = realised(&control);
    let old_panel = panel_of(&control);
    let containers = children_of(&old_panel);

    ItemsControl::set_items_panel(
        &control,
        Some(&ItemsPanelTemplate::create(TemplateFactory::new(horizontal_stack))),
    )
    .expect("ItemsPanel");
    root.layout().expect("layout");
    let new_panel = panel_of(&control);
    assert!(!new_panel.ptr_eq(&old_panel));
    assert!(children_of(&old_panel).is_empty());
    let moved = children_of(&new_panel);
    assert_eq!(moved.len(), 2);
    for (old, new) in containers.iter().zip(&moved) {
        assert!(old.ptr_eq(new), "the same containers, now in the new panel");
    }
}

fn opacity_style(target: u32, opacity: f64) -> Strong<DependencyObject> {
    let style = Style::create_for_target(TypeIndex(target));
    let setter = Setter::create_with(PropertyIndex(PROP_UIELEMENT_OPACITY), Value::F64(opacity));
    SetterBaseCollection::add(&Style::setters(&style), &setter).expect("setter");
    style
}

#[test]
fn item_container_style_applies_at_style_precedence() {
    let control = ItemsControl::create();
    let style = opacity_style(TYPE_CONTENTPRESENTER, 0.5);
    ItemsControl::set_item_container_style(&control, Some(&style)).expect("ItemContainerStyle");
    ItemsControl::set_items_source(&control, Value::Object(source(&[text("a")]))).expect("ItemsSource");
    let _root = realised(&control);

    let container = ItemsControl::container_from_index(&control, 0).expect("container");
    let opacity = PropertyIndex(PROP_UIELEMENT_OPACITY);
    assert_eq!(container.get_value(opacity), Value::F64(0.5));
    assert_eq!(container.base_value_source(opacity), BaseSource::Style);
    container.set_value(opacity, Value::F64(0.75)).expect("local");
    assert_eq!(container.get_value(opacity), Value::F64(0.75), "a local value beats the style");
}

#[test]
fn group_style_is_stored_and_unused_while_not_grouping() {
    let control = ItemsControl::create();
    let header = labelled_template("header");
    let level0 = GroupStyle::create();
    GroupStyle::set_header_template(&level0, Some(&header)).expect("HeaderTemplate");
    let header_style = opacity_style(TYPE_CONTENTCONTROL, 0.5);
    GroupStyle::set_header_container_style(&level0, Some(&header_style)).expect("style");
    let level1 = GroupStyle::create();
    GroupStyle::set_hides_if_empty(&level1, true).expect("HidesIfEmpty");
    let styles = ItemsControl::group_style(&control);
    assert!(ItemsControl::group_style_for_level(&control, 0).is_none(), "no styles yet");
    DependencyObjectCollection::append(&styles, Value::Object(level0.clone())).expect("append");
    DependencyObjectCollection::append(&styles, Value::Object(level1.clone())).expect("append");

    assert!(GroupStyle::header_template(&level0).is_some_and(|t| t.ptr_eq(&header)));
    assert!(GroupStyle::header_container_style(&level0).is_some_and(|s| s.ptr_eq(&header_style)));
    assert!(GroupStyle::hides_if_empty(&level1));
    assert!(ItemsControl::group_style_for_level(&control, 0).is_some_and(|g| g.ptr_eq(&level0)));
    assert!(
        ItemsControl::group_style_for_level(&control, 5).is_some_and(|g| g.ptr_eq(&level1)),
        "deeper levels use the last GroupStyle"
    );

    ItemsControl::set_items_source(&control, Value::Object(source(&[text("a"), text("b")])))
        .expect("ItemsSource");
    let _root = realised(&control);
    assert!(!ItemsControl::is_grouping(&control), "grouping data is Phase 7");
    assert_eq!(
        children_of(&panel_of(&control)).len(),
        2,
        "no group header container without IsGrouping"
    );
}

// Given_ItemsControl (RuntimeTests) ------------------------------------------------------------

/// `TextBlockItemTemplate`: `<DataTemplate><TextBlock Text="{Binding}"/></DataTemplate>`.
fn bound_text(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let text_block = TextBlock::create();
    uno_binding::set_binding(
        &text_block,
        PropertyIndex(PROP_TEXTBLOCK_TEXT),
        &uno_binding::Binding::create(),
    );
    text_block
}

fn child_text(container: &DependencyObject) -> Value {
    TextBlock::text(&ContentPresenter::child(container).expect("TextBlock"))
}

#[test]
fn when_container_set_then_content_should_be_set() {
    let sut = ItemsControl::create();
    ItemsControl::set_item_template(&sut, Some(&DataTemplate::create(TemplateFactory::new(bound_text))))
        .expect("ItemTemplate");
    let root = realised(&sut);
    ItemsControl::set_items_source(&sut, Value::Object(source(&[text("item 0")]))).expect("ItemsSource");
    root.layout().expect("layout");

    let cp = ItemsControl::container_from_item(&sut, &text("item 0")).expect("container");
    assert_eq!(ContentPresenter::content(&cp), text("item 0"));
    assert_eq!(child_text(&cp), text("item 0"));
}

#[test]
fn when_specifying_display_member_path_then_content_should_be_set() {
    let sut = ItemsControl::create();
    ItemsControl::set_display_member_path(&sut, "DisplayName").expect("DisplayMemberPath");
    let root = realised(&sut);
    let items: Vec<Value> = (0..3)
        .map(|i| Model::value(&[("DisplayName", text(&format!("item {i}")))]))
        .collect();
    ItemsControl::set_items_source(&sut, Value::Object(source(&items))).expect("ItemsSource");
    root.layout().expect("layout");

    // Uno's `cp.Content == DisplayName` assertion is an Uno detail (excluded on WinUI); WinUI's
    // container keeps the item as Content and shows the member through its TextBlock.
    for (i, item) in items.iter().enumerate() {
        let cp = ItemsControl::container_from_item(&sut, item).expect("container");
        assert_eq!(child_text(&cp), text(&format!("item {i}")), "TextBlock.Text at index {i}");
    }
}

#[test]
fn when_is_its_own_item_container_from_source() {
    let sut = ItemsControl::create();
    let root = realised(&sut);
    let tb = TextBlock::create();
    TextBlock::set_text(&tb, text("item 1")).expect("Text");
    let cc = uno_element::ContentControl::create();
    uno_element::ContentControl::set_content(&cc, text("item 2")).expect("Content");
    let ellipse = uno_element::Ellipse::create();
    let items = [Value::Object(tb.clone()), Value::Object(cc.clone()), Value::Object(ellipse.clone())];
    let source = source(&items);
    ItemsControl::set_items_source(&sut, Value::Object(source.clone())).expect("ItemsSource");
    root.layout().expect("layout");
    assert!(ItemsControl::container_from_item(&sut, &items[0]).is_some_and(|c| c.ptr_eq(&tb)));
    assert_eq!(TextBlock::text(&tb), text("item 1"));

    ItemsControl::set_items_source(&sut, Value::Object(source)).expect("same ItemsSource");
    root.layout().expect("layout");
    assert!(ItemsControl::container_from_item(&sut, &items[1]).is_some_and(|c| c.ptr_eq(&cc)));
    assert_eq!(uno_element::ContentControl::content(&cc), text("item 2"));
    assert!(ItemsControl::container_from_item(&sut, &items[2]).is_some_and(|c| c.ptr_eq(&ellipse)));
}

#[test]
fn when_no_item_template() {
    let sut = ItemsControl::create();
    ItemsControl::set_item_template(&sut, None).expect("ItemTemplate");
    ItemsControl::set_item_template_selector(&sut, None).expect("selector");
    let root = realised(&sut);
    ItemsControl::set_items_source(&sut, Value::Object(source(&[text("Item 1")]))).expect("ItemsSource");
    root.layout().expect("layout");

    let cp = ItemsControl::container_from_item(&sut, &text("Item 1")).expect("container");
    assert_eq!(ContentPresenter::content(&cp), text("Item 1"));
    assert_eq!(child_text(&cp), text("Item 1"));
}

fn foreground_style(target: u32, property: u32, color: &str) -> Strong<DependencyObject> {
    let style = Style::create_for_target(TypeIndex(target));
    let setter = Setter::create_with(
        PropertyIndex(property),
        Value::Object(SolidColorBrush::from_string(color).expect("brush")),
    );
    SetterBaseCollection::add(&Style::setters(&style), &setter).expect("setter");
    style
}

fn style_of(element: &DependencyObject) -> Value {
    element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE))
}

#[test]
fn check_item_container_style_text_block() {
    let container_style = foreground_style(TYPE_TEXTBLOCK, PROP_TEXTBLOCK_FOREGROUND, "Green");
    let item_style = foreground_style(TYPE_TEXTBLOCK, PROP_TEXTBLOCK_FOREGROUND, "Red");
    let blocks: Vec<_> = ["First", "Second", "Third"]
        .iter()
        .map(|label| {
            let tb = TextBlock::create();
            TextBlock::set_text(&tb, text(label)).expect("Text");
            tb
        })
        .collect();
    blocks[1]
        .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), Value::Object(item_style.clone()))
        .expect("Style");
    let sut = ItemsControl::create();
    ItemsControl::set_item_container_style(&sut, Some(&container_style)).expect("ItemContainerStyle");
    let items: Vec<Value> = blocks.iter().map(|tb| Value::Object(tb.clone())).collect();
    ItemsControl::set_items_source(&sut, Value::Object(source(&items))).expect("ItemsSource");
    let _root = realised(&sut);

    assert_eq!(style_of(&blocks[0]), Value::Object(container_style.clone()));
    assert_eq!(style_of(&blocks[1]), Value::Object(item_style));
    assert_eq!(style_of(&blocks[2]), Value::Object(container_style));
}

#[test]
fn check_item_container_style_content_control() {
    // The XAML styles also re-template the ContentControl; the assertions are on Style only.
    let container_style = foreground_style(TYPE_CONTENTCONTROL, PROP_CONTROL_FOREGROUND, "Red");
    let item_style = foreground_style(TYPE_CONTENTCONTROL, PROP_CONTROL_FOREGROUND, "Green");
    let controls: Vec<_> = ["First", "Second", "Third"]
        .iter()
        .map(|label| {
            let cc = uno_element::ContentControl::create();
            uno_element::ContentControl::set_content(&cc, text(label)).expect("Content");
            cc
        })
        .collect();
    controls[1]
        .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), Value::Object(item_style.clone()))
        .expect("Style");
    let sut = ItemsControl::create();
    ItemsControl::set_item_container_style(&sut, Some(&container_style)).expect("ItemContainerStyle");
    let items: Vec<Value> = controls.iter().map(|cc| Value::Object(cc.clone())).collect();
    ItemsControl::set_items_source(&sut, Value::Object(source(&items))).expect("ItemsSource");
    let _root = realised(&sut);

    assert_eq!(style_of(&controls[0]), Value::Object(container_style.clone()));
    assert_eq!(style_of(&controls[1]), Value::Object(item_style));
    assert_eq!(style_of(&controls[2]), Value::Object(container_style));
}

/// `TestTemplateSelector` with no template set (selects null).
fn test_template_selector() -> Strong<DependencyObject> {
    DataTemplateSelector::create_derived(TypeIndex(TYPE_DATATEMPLATESELECTOR), &CUSTOM_VTABLE, None)
}

fn explicit_items_test(make: fn() -> Strong<DependencyObject>, content: u32, template: u32, selector: u32) -> bool {
    let data_template = DataTemplate::create(TemplateFactory::new(bound_text));
    let test_selector = test_template_selector();
    let containers: Vec<_> = ["First", "Second", "Third"]
        .iter()
        .map(|label| {
            let container = make();
            container.set_value(PropertyIndex(content), text(label)).expect("Content");
            container
                .set_value(PropertyIndex(template), Value::Object(data_template.clone()))
                .expect("ContentTemplate");
            container
                .set_value(PropertyIndex(selector), Value::Object(test_selector.clone()))
                .expect("ContentTemplateSelector");
            container
        })
        .collect();
    let sut = ItemsControl::create();
    let items: Vec<Value> = containers.iter().map(|c| Value::Object(c.clone())).collect();
    ItemsControl::set_items_source(&sut, Value::Object(source(&items))).expect("ItemsSource");
    let root = realised(&sut);
    let assert_kept = |containers: &[Strong<DependencyObject>]| {
        for (container, label) in containers.iter().zip(["First", "Second", "Third"]) {
            assert_eq!(container.get_value(PropertyIndex(content)), text(label));
            assert_ne!(container.get_value(PropertyIndex(template)), Value::Null);
            assert_ne!(container.get_value(PropertyIndex(selector)), Value::Null);
        }
    };
    for item in &items {
        assert!(ItemsControl::container_from_item(&sut, item).is_some_and(|c| Value::Object(c) == *item));
    }
    assert_kept(&containers);

    ItemsControl::set_items_source(&sut, Value::Null).expect("clear ItemsSource");
    root.layout().expect("layout");
    assert_kept(&containers);
    true
}

#[test]
fn when_content_control_container_recycled_and_explicit_item() {
    assert!(explicit_items_test(
        uno_element::ContentControl::create,
        PROP_CONTENTCONTROL_CONTENT,
        PROP_CONTENTCONTROL_CONTENTTEMPLATE,
        PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR,
    ));
}

#[test]
fn when_content_presenter_container_recycled_and_explicit_item() {
    assert!(explicit_items_test(
        ContentPresenter::create,
        PROP_CONTENTPRESENTER_CONTENT,
        PROP_CONTENTPRESENTER_CONTENTTEMPLATE,
        PROP_CONTENTPRESENTER_CONTENTTEMPLATESELECTOR,
    ));
}

/// `<DataTemplate><ContentControl Content="{Binding}"/></DataTemplate>`.
fn bound_content_control(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let cc = uno_element::ContentControl::create();
    uno_binding::set_binding(&cc, PropertyIndex(PROP_CONTENTCONTROL_CONTENT), &uno_binding::Binding::create());
    cc
}

#[test]
fn when_content_presenter_container_recycled_and_content_control_template() {
    let items = [text("First"), text("Second")];
    let source = source(&items);
    let sut = ItemsControl::create();
    ItemsControl::set_items_source(&sut, Value::Object(source.clone())).expect("ItemsSource");
    ItemsControl::set_item_template(&sut, Some(&DataTemplate::create(TemplateFactory::new(bound_content_control))))
        .expect("ItemTemplate");
    let root = realised(&sut);
    let check = || {
        for item in &items {
            let cp = ItemsControl::container_from_item(&sut, item).expect("container");
            assert_ne!(ContentPresenter::content(&cp), Value::Null);
            // `VisualTreeHelper.GetChild(cp, 0)`: the presenter's one visual child.
            let inner = ContentPresenter::child(&cp).expect("inner ContentControl");
            assert_eq!(uno_element::ContentControl::content(&inner), *item);
            assert!(
                uno_binding::get_binding_expression(&inner, PropertyIndex(PROP_CONTENTCONTROL_CONTENT))
                    .is_some()
            );
        }
    };
    check();

    ItemsControl::set_items_source(&sut, Value::Null).expect("clear");
    root.layout().expect("layout");
    ItemsControl::set_items_source(&sut, Value::Object(source)).expect("again");
    root.layout().expect("layout");
    check();
}

/// The nested template: `<ItemsControl ItemsSource="{Binding NestedSource}">` with a 50x50
/// `Rectangle` item template.
fn fifty_square(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let rectangle = uno_element::Rectangle::create();
    support::set_f64(&rectangle, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&rectangle, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    rectangle
}

fn nested_items_control(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let inner = ItemsControl::create();
    ItemsControl::set_item_template(&inner, Some(&DataTemplate::create(TemplateFactory::new(fifty_square))))
        .expect("ItemTemplate");
    uno_binding::set_binding(
        &inner,
        PropertyIndex(PROP_ITEMSCONTROL_ITEMSSOURCE),
        &uno_binding::Binding::with_path("NestedSource"),
    );
    inner
}

#[test]
fn when_nested_items_control_recycle_template() {
    let initial = [Model::value(&[("NestedSource", Value::Object(source(&[Value::Null])))])];
    let reset = [Model::value(&[("NestedSource", Value::Object(source(&[])))])];
    let sut = ItemsControl::create();
    ItemsControl::set_items_source(&sut, Value::Object(source(&initial))).expect("ItemsSource");
    ItemsControl::set_item_template(&sut, Some(&DataTemplate::create(TemplateFactory::new(nested_items_control))))
        .expect("ItemTemplate");
    let root = realised(&sut);
    let item = ItemsControl::container_from_item(&sut, &initial[0]).expect("initial item");
    assert_eq!(UIElement::render_size(&item).height, 50.0, "initial height of 50");

    ItemsControl::set_items_source(&sut, Value::Object(source(&reset))).expect("reset");
    root.layout().expect("layout");
    let item = ItemsControl::container_from_item(&sut, &reset[0]).expect("reset item");
    assert_eq!(UIElement::render_size(&item).height, 0.0, "re-measured to 0");
}

fn containers_opacity(sut: &DependencyObject) -> [Value; 2] {
    let opacity = PropertyIndex(PROP_UIELEMENT_OPACITY);
    [0, 1].map(|i| {
        ItemsControl::container_from_index(sut, i)
            .expect("container")
            .get_value(opacity)
    })
}

#[test]
fn when_item_container_style_set_after_containers_realized() {
    let sut = ItemsControl::create();
    ItemsControl::set_items_source(&sut, Value::Object(source(&[text("a"), text("b")]))).expect("ItemsSource");
    let root = realised(&sut);
    assert!(ItemsControl::container_from_index(&sut, 1).is_some());

    ItemsControl::set_item_container_style(&sut, Some(&opacity_style(TYPE_CONTENTPRESENTER, 0.5)))
        .expect("style");
    root.layout().expect("layout");
    assert_eq!(containers_opacity(&sut), [Value::F64(0.5), Value::F64(0.5)]);

    ItemsControl::set_item_container_style(&sut, None).expect("clear");
    root.layout().expect("layout");
    assert_eq!(containers_opacity(&sut), [Value::F64(1.0), Value::F64(1.0)]);
}

fn select_ctx_style(
    selector: &DependencyObject,
    _item: &Value,
    _container: Option<&DependencyObject>,
) -> Option<Strong<DependencyObject>> {
    StyleSelector::ctx(selector)?
        .downcast_ref::<Strong<DependencyObject>>()
        .cloned()
}

static TEST_STYLE_SELECTOR_OVERRIDES: StyleSelectorOverrides = StyleSelectorOverrides {
    select_style_core: Some(select_ctx_style),
};

static TEST_STYLE_SELECTOR_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_STYLESELECTOR),
    base: Some(StyleSelector::class_vtable()),
    overrides: Some(&TEST_STYLE_SELECTOR_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `TestStyleSelector { Style = style }`.
fn test_style_selector(style: Strong<DependencyObject>) -> Strong<DependencyObject> {
    StyleSelector::create_derived(TypeIndex(TYPE_STYLESELECTOR), &TEST_STYLE_SELECTOR_VTABLE, Some(Rc::new(style)))
}

#[test]
fn when_item_container_style_selector_set_after_containers_realized() {
    let sut = ItemsControl::create();
    ItemsControl::set_items_source(&sut, Value::Object(source(&[text("a"), text("b")]))).expect("ItemsSource");
    let root = realised(&sut);
    assert!(ItemsControl::container_from_index(&sut, 1).is_some());

    let selector = test_style_selector(opacity_style(TYPE_CONTENTPRESENTER, 0.5));
    ItemsControl::set_item_container_style_selector(&sut, Some(&selector)).expect("selector");
    root.layout().expect("layout");
    assert_eq!(containers_opacity(&sut), [Value::F64(0.5), Value::F64(0.5)]);
}

#[test]
fn when_item_container_style_selector_set_while_item_container_style_set() {
    let sut = ItemsControl::create();
    ItemsControl::set_items_source(&sut, Value::Object(source(&[text("a"), text("b")]))).expect("ItemsSource");
    let root = realised(&sut);
    ItemsControl::set_item_container_style(&sut, Some(&opacity_style(TYPE_CONTENTPRESENTER, 0.5)))
        .expect("style");
    root.layout().expect("layout");
    assert_eq!(containers_opacity(&sut), [Value::F64(0.5), Value::F64(0.5)]);

    let selector = test_style_selector(opacity_style(TYPE_CONTENTPRESENTER, 0.25));
    ItemsControl::set_item_container_style_selector(&sut, Some(&selector)).expect("selector");
    root.layout().expect("layout");
    assert_eq!(containers_opacity(&sut), [Value::F64(0.5), Value::F64(0.5)], "the selector is ignored");

    ItemsControl::set_item_container_style(&sut, None).expect("clear");
    root.layout().expect("layout");
    assert_eq!(containers_opacity(&sut), [Value::F64(0.25), Value::F64(0.25)], "the selector takes over");
}

// Given_ItemsControl (UnitTests) ---------------------------------------------------------------

fn counting_border(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    TEMPLATE_COUNT.with(|count| count.set(count.get() + 1));
    Border::create()
}

/// An ItemsControl with the counting template, its panel realised.
fn counting_items_control() -> Strong<DependencyObject> {
    TEMPLATE_COUNT.with(|count| count.set(0));
    let sut = ItemsControl::create();
    ItemsControl::set_item_template(&sut, Some(&DataTemplate::create(TemplateFactory::new(counting_border))))
        .expect("ItemTemplate");
    measured(&sut);
    sut
}

thread_local! {
    static ITEMS_CHANGED: RefCell<Vec<(CollectionChange, u32)>> = const { RefCell::new(Vec::new()) };
    static VECTOR_CHANGED: Cell<u32> = const { Cell::new(0) };
}

fn record_items_changed(_control: &Strong<DependencyObject>, change: CollectionChange, index: u32) {
    ITEMS_CHANGED.with(|changes| changes.borrow_mut().push((change, index)));
}

static MY_ITEMS_CONTROL_OVERRIDES: ItemsControlOverrides = ItemsControlOverrides {
    on_items_changed: Some(record_items_changed),
    ..ItemsControlOverrides::NONE
};

static MY_ITEMS_CONTROL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_ITEMSCONTROL),
    base: Some(ItemsControl::class_vtable()),
    overrides: Some(&MY_ITEMS_CONTROL_OVERRIDES),
    ..ClassVTable::EMPTY
};

extern "C" fn count_vector_changed(_ctx: *mut c_void, _change: CollectionChange, _index: u32) {
    VECTOR_CHANGED.with(|count| count.set(count.get() + 1));
}

#[test]
fn when_items_changed() {
    ITEMS_CHANGED.with(|changes| changes.borrow_mut().clear());
    VECTOR_CHANGED.with(|count| count.set(0));
    let sut = ItemsControl::create_derived(TypeIndex(TYPE_ITEMSCONTROL), &MY_ITEMS_CONTROL_VTABLE);
    let items = ItemsControl::items(&sut);
    ItemCollection::add_vector_changed(&items, count_vector_changed, std::ptr::null_mut());
    assert_eq!(ITEMS_CHANGED.with(|c| c.borrow().len()), 0);
    assert_eq!(VECTOR_CHANGED.with(Cell::get), 0);

    ItemCollection::append(&items, Value::Object(Border::create()));
    assert_eq!(ITEMS_CHANGED.with(|c| c.borrow().clone()), vec![(CollectionChange::ItemInserted, 0)]);
    assert_eq!(VECTOR_CHANGED.with(Cell::get), 1);

    ItemCollection::remove_at(&items, 0).expect("RemoveAt");
    assert_eq!(ITEMS_CHANGED.with(|c| c.borrow().len()), 2);
    assert_eq!(VECTOR_CHANGED.with(Cell::get), 2);
    assert_eq!(ItemCollection::size(&items), 0);
}

/// `new ControlTemplate(null, (_, _) => itemsPresenter)` / `new ItemsPanelTemplate(null,
/// (_, _) => panel)`: the recipe returns the prepared element in its context.
fn the_prepared(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    cx.ctx()
        .and_then(|ctx| ctx.downcast_ref::<Strong<DependencyObject>>())
        .cloned()
        .expect("the prepared element")
}

#[test]
fn when_templated_parent_before_loading() {
    let items_presenter = ItemsPresenter::create();
    let style = Style::create_for_target(TypeIndex(TYPE_ITEMSCONTROL));
    let template =
        ControlTemplate::create(TemplateFactory::with_context(the_prepared, Rc::new(items_presenter.clone())));
    let setter = Setter::create_with(PropertyIndex(PROP_CONTROL_TEMPLATE), Value::Object(template));
    SetterBaseCollection::add(&Style::setters(&style), &setter).expect("setter");
    let panel = StackPanel::create();
    let sut = ItemsControl::create();
    ItemsControl::set_items_panel(
        &sut,
        Some(&ItemsPanelTemplate::create(TemplateFactory::with_context(the_prepared, Rc::new(panel.clone())))),
    )
    .expect("ItemsPanel");
    ItemCollection::append(&ItemsControl::items(&sut), Value::Object(Border::create()));
    sut.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), Value::Object(style)).expect("Style");

    assert!(ItemsControl::items_presenter(&sut).is_none());
    Control::apply_template(&sut).expect("ApplyTemplate");
    measured(&sut);
    assert!(ItemsControl::items_presenter(&sut).is_some_and(|p| p.ptr_eq(&items_presenter)));
    assert!(ItemsControl::items_panel_root(&sut).is_some_and(|p| p.ptr_eq(&panel)));
    assert_eq!(children_of(&panel).len(), 1);
}

#[test]
fn when_on_items_source_changed() {
    let sut = counting_items_control();
    ItemsControl::set_items_source(&sut, Value::Object(source(&[text("Item1")]))).expect("ItemsSource");
    assert_eq!(template_count(), 1);
}

/// `CheckItemsSourceChanged`: the panel's children follow the source, each at its index (Uno's
/// internal `IndexForItemContainer` is `IndexFromContainer` here).
fn check_items_source_changed(operation: fn(&DependencyObject)) -> bool {
    let source = source(&(0..5).map(|i| text(&format!("item {i}"))).collect::<Vec<_>>());
    let sut = counting_items_control();
    ItemsControl::set_items_source(&sut, Value::Object(source.clone())).expect("ItemsSource");
    let check = || {
        let children = children_of(&panel_of(&sut));
        assert_eq!(children.len() as u32, ItemCollection::size(&source));
        for (i, child) in children.iter().enumerate() {
            assert_eq!(ItemsControl::index_from_container(&sut, child), i as i32);
            assert_eq!(
                ItemsControl::item_from_container(&sut, child),
                ItemCollection::get_at(&source, i as u32).expect("item")
            );
        }
    };
    check();
    operation(&source);
    check();
    true
}

#[test]
fn when_on_items_source_changed_after_remove_then_indexes_are_recalculated() {
    assert!(check_items_source_changed(|list| ItemCollection::remove_at(list, 1).expect("RemoveAt")));
}

#[test]
fn when_on_items_source_changed_after_insert_then_indexes_are_recalculated() {
    assert!(check_items_source_changed(|list| ItemCollection::insert_at(list, 2, text("new item")).expect("Insert")));
}

#[test]
fn when_on_items_source_changed_after_add_then_indexes_are_recalculated() {
    assert!(check_items_source_changed(|list| {
        ItemCollection::append(list, text("new item at the end"));
    }));
}

#[test]
fn when_on_items_source_changed_after_clear_then_indexes_are_recalculated() {
    assert!(check_items_source_changed(ItemCollection::clear));
}

#[test]
fn when_on_items_source_changed_after_move_then_indexes_are_recalculated() {
    // `ObservableCollection.Move(1, 3)`: the vector has no Move, so remove then insert.
    assert!(check_items_source_changed(|list| {
        let item = ItemCollection::get_at(list, 1).expect("item");
        ItemCollection::remove_at(list, 1).expect("RemoveAt");
        ItemCollection::insert_at(list, 3, item).expect("Insert");
    }));
}

#[test]
fn when_on_items_source_changed_after_replace_then_indexes_are_recalculated() {
    assert!(check_items_source_changed(|list| ItemCollection::set_at(list, 1, text("new index 1")).expect("SetAt")));
}

/// `When_ObservableVector*Changed`/`When_ObservableCollectionChanged`: templates realise per
/// item; a replaced item realises a new template (no template pooling here).
fn observable_source_changes(items: [Value; 3], added: Value, replacement: Value) -> u32 {
    let source = source(&items);
    let sut = counting_items_control();
    assert_eq!(template_count(), 0);
    ItemsControl::set_items_source(&sut, Value::Object(source.clone())).expect("ItemsSource");
    assert_eq!(template_count(), 3);
    assert_eq!(ItemCollection::size(&ItemsControl::items(&sut)), 3);
    assert_eq!(children_of(&panel_of(&sut)).len(), 3);

    ItemCollection::append(&source, added);
    assert_eq!(template_count(), 4);
    assert_eq!(children_of(&panel_of(&sut)).len(), 4);

    assert!(ItemCollection::remove(&source, &items[0]));
    assert_eq!(template_count(), 4);
    assert_eq!(ItemCollection::size(&ItemsControl::items(&sut)), 3);
    assert_eq!(children_of(&panel_of(&sut)).len(), 3);

    ItemCollection::set_at(&source, 0, replacement).expect("SetAt");
    assert_eq!(template_count(), 5, "FrameworkTemplatePool is not ported: a new template");
    assert_eq!(children_of(&panel_of(&sut)).len(), 3);
    template_count()
}

#[test]
fn when_observable_vector_int_changed() {
    assert_eq!(
        observable_source_changes([Value::I32(1), Value::I32(2), Value::I32(3)], Value::I32(4), Value::I32(5)),
        5
    );
}

#[test]
fn when_observable_vector_string_changed() {
    assert_eq!(
        observable_source_changes([text("1"), text("2"), text("3")], text("4"), text("5")),
        5
    );
}

#[test]
fn when_observable_collection_changed() {
    assert_eq!(
        observable_source_changes([Value::I32(1), Value::I32(2), Value::I32(3)], Value::I32(4), Value::I32(5)),
        5
    );
}

/// `BuildBasicContainerStyle`: an empty container style.
fn basic_container_style() -> Strong<DependencyObject> {
    Style::create_for_target(TypeIndex(TYPE_CONTENTPRESENTER))
}

#[test]
fn when_container_style_set() {
    let source = source(&[Value::I32(1), Value::I32(2), Value::I32(3)]);
    let sut = counting_items_control();
    ItemsControl::set_item_container_style(&sut, Some(&basic_container_style())).expect("style");
    Control::apply_template(&sut).expect("ApplyTemplate");
    assert_eq!(template_count(), 0);
    ItemsControl::set_items_source(&sut, Value::Object(source.clone())).expect("ItemsSource");
    assert_eq!(template_count(), 3);
    ItemCollection::append(&source, Value::I32(4));
    assert_eq!(template_count(), 4);
    assert!(ItemCollection::remove(&source, &Value::I32(1)));
    assert_eq!(template_count(), 4);
}

#[test]
fn when_items_source_changes_items_vector_changed_triggered() {
    VECTOR_CHANGED.with(|count| count.set(0));
    let list_view = ItemsControl::create();
    let items = ItemsControl::items(&list_view);
    ItemCollection::add_vector_changed(&items, count_vector_changed, std::ptr::null_mut());

    ItemsControl::set_items_source(&list_view, Value::Object(source(&[Value::I32(1), Value::I32(2)])))
        .expect("ItemsSource");
    assert_eq!(VECTOR_CHANGED.with(Cell::get), 1);
    assert_eq!(ItemCollection::size(&items), 2);

    ItemsControl::set_items_source(&list_view, Value::Object(source(&[Value::I32(3), Value::I32(4)])))
        .expect("ItemsSource");
    assert_eq!(VECTOR_CHANGED.with(Cell::get), 2);
    assert_eq!(ItemCollection::size(&items), 2);

    ItemsControl::set_items_source(&list_view, Value::Null).expect("ItemsSource");
    assert_eq!(VECTOR_CHANGED.with(Cell::get), 3);
    assert_eq!(ItemCollection::size(&items), 0);
}

#[test]
fn when_collection_reset() {
    let sut = counting_items_control();
    ItemsControl::set_item_container_style(&sut, Some(&basic_container_style())).expect("style");
    Control::apply_template(&sut).expect("ApplyTemplate");
    let c = source(&[text("One"), text("Two"), text("Three")]);
    ItemsControl::set_items_source(&sut, Value::Object(c.clone())).expect("ItemsSource");
    assert_eq!(template_count(), 3);
    assert_eq!(ItemCollection::size(&ItemsControl::items(&sut)), 3);

    // `BatchUpdate` raises one Reset: every container is regenerated (WinUI; no pooling).
    ItemCollection::replace_all(
        &c,
        ["One", "Two", "Three", "Four", "Five"].iter().map(|s| text(s)).collect(),
    );
    assert_eq!(ItemCollection::size(&ItemsControl::items(&sut)), 5);
    assert_eq!(template_count(), 8);
    for item in ["One", "Four", "Five"] {
        assert!(ItemsControl::container_from_item(&sut, &text(item)).is_some());
    }
}

#[test]
fn when_collection_append() {
    let sut = counting_items_control();
    ItemsControl::set_item_container_style(&sut, Some(&basic_container_style())).expect("style");
    Control::apply_template(&sut).expect("ApplyTemplate");
    let c = source(&[]);
    ItemsControl::set_items_source(&sut, Value::Object(c.clone())).expect("ItemsSource");
    for (expected, item) in ["One", "Two", "Three"].iter().enumerate() {
        ItemCollection::append(&c, text(item));
        assert_eq!(template_count(), expected as u32 + 1);
    }
    assert_eq!(ItemCollection::size(&ItemsControl::items(&sut)), 3);
    ItemCollection::append(&c, text("Four"));
    assert_eq!(ItemCollection::size(&ItemsControl::items(&sut)), 4);
    assert_eq!(template_count(), 4);
}

#[test]
fn items_source_refuses_a_non_collection() {
    let sut = ItemsControl::create();
    assert_eq!(
        ItemsControl::set_items_source(&sut, text("not a collection")),
        Err(uno_props::PropertyError::InvalidValue),
        "OnItemsSourceChanged's E_INVALIDARG"
    );
}

// Given_ItemsPresenter ------------------------------------------------------------------------

/// The ItemsControl template: one ItemsPresenter set up by the `configure` in its context.
fn configured_presenter(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let presenter = ItemsPresenter::create();
    if let Some(configure) = cx.ctx().and_then(|ctx| ctx.downcast_ref::<fn(&Strong<DependencyObject>)>()) {
        configure(&presenter);
    }
    presenter
}

fn items_control_with_presenter(configure: fn(&Strong<DependencyObject>)) -> Strong<DependencyObject> {
    let ic = ItemsControl::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_ITEMSCONTROL),
        TemplateFactory::with_context(configured_presenter, Rc::new(configure)),
    );
    Control::set_template(&ic, Some(&template)).expect("Template");
    ic
}

/// `<DataTemplate><Border Padding="10"><TextBlock Text="{Binding}"/></Border></DataTemplate>`.
fn padded_bound_text(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let border = Border::create();
    support::set_thickness(
        &border,
        PROP_BORDER_PADDING,
        Thickness { left: 10.0, top: 10.0, right: 10.0, bottom: 10.0 },
    );
    Border::set_child(&border, Some(&bound_text(cx))).expect("Child");
    border
}

fn host_text(host: &DependencyObject) -> Value {
    let border = ContentPresenter::child(host).expect("Border");
    TextBlock::text(&Border::child(&border).expect("TextBlock"))
}

fn header_template_setup(presenter: &Strong<DependencyObject>) {
    presenter
        .set_value(PropertyIndex(PROP_ITEMSPRESENTER_HEADER), text("initial header value"))
        .expect("Header");
    presenter
        .set_value(
            PropertyIndex(PROP_ITEMSPRESENTER_HEADERTEMPLATE),
            Value::Object(DataTemplate::create(TemplateFactory::new(padded_bound_text))),
        )
        .expect("HeaderTemplate");
}

#[test]
fn when_header_template() {
    let ic = items_control_with_presenter(header_template_setup);
    let root = realised(&ic);
    let sut = Control::template_root(&ic).expect("ItemsPresenter");
    let header = ItemsPresenter::header_host(&sut).expect("header host");
    assert_eq!(host_text(&header), text("initial header value"));

    sut.set_value(PropertyIndex(PROP_ITEMSPRESENTER_HEADER), text("updated header value"))
        .expect("Header");
    root.layout().expect("layout");
    assert_eq!(host_text(&header), text("updated header value"));
}

fn footer_template_setup(presenter: &Strong<DependencyObject>) {
    presenter
        .set_value(PropertyIndex(PROP_ITEMSPRESENTER_FOOTER), text("initial footer value"))
        .expect("Footer");
    presenter
        .set_value(
            PropertyIndex(PROP_ITEMSPRESENTER_FOOTERTEMPLATE),
            Value::Object(DataTemplate::create(TemplateFactory::new(padded_bound_text))),
        )
        .expect("FooterTemplate");
}

#[test]
fn when_footer_template() {
    let ic = items_control_with_presenter(footer_template_setup);
    let root = realised(&ic);
    let sut = Control::template_root(&ic).expect("ItemsPresenter");
    let footer = ItemsPresenter::footer_host(&sut).expect("footer host");
    assert_eq!(host_text(&footer), text("initial footer value"));

    sut.set_value(PropertyIndex(PROP_ITEMSPRESENTER_FOOTER), text("updated footer value"))
        .expect("Footer");
    root.layout().expect("layout");
    assert_eq!(host_text(&footer), text("updated footer value"));
}

fn empty_text_block() -> Value {
    let text_block = TextBlock::create();
    TextBlock::set_text(&text_block, text("empty")).expect("Text");
    Value::Object(text_block)
}

fn footer_text_block_setup(presenter: &Strong<DependencyObject>) {
    presenter
        .set_value(PropertyIndex(PROP_ITEMSPRESENTER_FOOTER), empty_text_block())
        .expect("Footer");
}

fn header_text_block_setup(presenter: &Strong<DependencyObject>) {
    presenter
        .set_value(PropertyIndex(PROP_ITEMSPRESENTER_HEADER), empty_text_block())
        .expect("Header");
}

/// `When_Header_Binding`/`When_Footer_Binding`: a UIElement header/footer inherits the
/// ItemsControl's DataContext.
fn header_footer_binding(configure: fn(&Strong<DependencyObject>), header: bool) -> bool {
    let ic = items_control_with_presenter(configure);
    let root = realised(&ic);
    let presenter = Control::template_root(&ic).expect("ItemsPresenter");
    let host = if header {
        ItemsPresenter::header_host(&presenter)
    } else {
        ItemsPresenter::footer_host(&presenter)
    }
    .expect("host");
    let tb = ContentPresenter::child(&host).expect("TextBlock");
    assert_eq!(tb.get_value(data_context()), Value::Null);

    uno_binding::set_binding(&tb, PropertyIndex(PROP_TEXTBLOCK_TEXT), &uno_binding::Binding::with_path("MyText"));
    let model = Model::value(&[("MyText", text("test value"))]);
    ic.set_value(data_context(), model.clone()).expect("DataContext");
    root.layout().expect("layout");
    assert_eq!(tb.get_value(data_context()), model);
    assert_eq!(TextBlock::text(&tb), text("test value"));
    true
}

#[test]
fn when_footer_binding() {
    assert!(header_footer_binding(footer_text_block_setup, false));
}

#[test]
fn when_header_binding() {
    assert!(header_footer_binding(header_text_block_setup, true));
}
