//! Content-control tests (CTRL-01, CTRL-04): `ContentControl`, `ContentPresenter`,
//! `UserControl`, `Border`, `Viewbox` and the `Control` carry-overs.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ContentControl.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ContentPresenter.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ContentControl_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Control.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/UserControl_Partial.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentPresenter.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentControl.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_UserControl.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/UserControlTests/Given_UserControl.cs
//!
//! Written from the WinUI sources first; ported Uno rows keep their names (snake_case). Uno's
//! XAML test pages become code-built trees, `FindName` into a DataTemplate (an Uno-only walk)
//! becomes the presenter's hosted child, and `UITestHelper.Load` becomes a `TestRoot` layout.

mod support;

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ffi::c_void;
use std::rc::Rc;

use support::TestRoot;
use uno_base::Strong;
use uno_binding::{Binding, BindableObject, ExternalObjectReference, PropertyChangeFn, SourceError};
use uno_element::automation::{FrameworkElementAutomationPeer, window_root_children};
use uno_element::page::Page;
use uno_element::{
    Border, Button, ContentControl, ContentControlOverrides, ContentPresenter, Control,
    ControlTemplate, DataTemplate, Grid, Panel, StackPanel, TemplateContext,
    TemplateFactory, TextBlock, UIElement, UserControl, VisualTreeHelper,
};
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex, is_assignable_from, property_info};
use uno_meta::tables::{
    PROP_CONTENTCONTROL_CONTENT, PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR,
    PROP_CONTENTPRESENTER_CONTENT, PROP_CONTROL_HORIZONTALCONTENTALIGNMENT, PROP_CONTROL_TEMPLATE,
    PROP_CONTROL_VERTICALCONTENTALIGNMENT, PROP_FLAG_ATTACHED, PROP_FRAMEWORKELEMENT_DATACONTEXT,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_NAME, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_TEXTBLOCK_TEXT, PROP_USERCONTROL_CONTENT, TYPE_BORDER, TYPE_BUTTON, TYPE_CONTENTCONTROL,
    TYPE_CONTROL, TYPE_DEPENDENCYOBJECT, TYPE_PAGE, TYPE_PANEL, TYPE_TEXTBLOCK, TYPE_UIELEMENT, TYPE_USERCONTROL,
    VALUE_KIND_I32,
};
use uno_props::{
    ClassVTable, DependencyObject, DependencyProperty, PropertyChange, PropertyMetadata, Value,
};
use uno_types::SizeF;

fn window() -> TestRoot {
    TestRoot::new(
        SizeF {
            width: 400.0,
            height: 300.0,
        },
        1.0,
    )
}

fn text(value: &str) -> Value {
    Value::Str(Rc::from(value))
}

fn text_of(element: &DependencyObject) -> String {
    match TextBlock::text(element) {
        Value::Str(text) => text.to_string(),
        Value::Null => String::new(),
        other => panic!("TextBlock.Text is not a string: {other:?}"),
    }
}

/// Loads `element` as the window content and runs one layout pass.
fn load(element: &Strong<DependencyObject>) -> TestRoot {
    let root = window();
    root.set_content(element);
    root.layout().expect("layout");
    root
}

/// A test-only Panel whose `OnCreateAutomationPeer` returns a `FrameworkElementAutomationPeer`.
static PEER_PANEL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PANEL),
    base: Some(Panel::class_vtable()),
    for_each_child: Panel::class_vtable().for_each_child,
    on_create_automation_peer: Some(create_peer_panel_peer),
    ..ClassVTable::EMPTY
};

/// `<DataTemplate><Border/></DataTemplate>`.
fn border_recipe(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    Border::create()
}

fn create_peer_panel_peer(element: &Strong<DependencyObject>) -> Option<Strong<DependencyObject>> {
    Some(FrameworkElementAutomationPeer::create(element))
}

// ---------------------------------------------------------------------------------------------
// Task 1: the tracer and the ContentControl overridables.
// ---------------------------------------------------------------------------------------------

/// A ContentControl with string content shows it through its default template's
/// ContentPresenter as an implicit TextBlock (`CContentPresenter::CreateDefaultContent`), the
/// presenter reports it as `ContentTemplateRoot`, and the control has no peer of its own, as in
/// WinUI, so the window peer walk descends through it.
#[test]
fn tracer_string_content_flows_through_the_template_presenter() {
    let control = ContentControl::create();
    ContentControl::set_content(&control, text("hi")).expect("Content");
    let root = load(&control);

    let presenter = Control::template_root(&control).expect("the default template applied");
    assert!(
        ContentPresenter::content(&presenter) == text("hi"),
        "the presenter's Content is template-bound to the control's"
    );
    let text_block = ContentPresenter::child(&presenter).expect("hosted child");
    assert!(ContentPresenter::has_generated_text_block(&presenter));
    assert_eq!(text_of(&text_block), "hi");
    assert!(
        ContentControl::content_template_root(&control).is_some_and(|r| r.ptr_eq(&text_block)),
        "ContentTemplateRoot is the template presenter's child"
    );

    assert!(
        FrameworkElementAutomationPeer::create_peer_for_element(&control).is_none(),
        "WinUI gives ContentControl no automation peer"
    );
    assert!(FrameworkElementAutomationPeer::create_peer_for_element(&presenter).is_none());
    drop(root);

    // The peer walk descends through the ContentControl and its presenter to a peered content.
    let control = ContentControl::create();
    let peered = Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &PEER_PANEL_VTABLE);
    ContentControl::set_content(&control, Value::Object(peered.clone())).expect("Content");
    let root = load(&control);
    let top = window_root_children(&root.content_root());
    assert_eq!(top.len(), 1, "one peer under the window root");
    assert!(
        FrameworkElementAutomationPeer::owner(&top[0]).is_ok_and(|owner| owner.ptr_eq(&peered)),
        "the walk reaches the content through ContentControl and ContentPresenter"
    );
}

/// Flagged assumption (CTRL-01): a null Content gives the presenter no child and no implicit
/// TextBlock (ContentPresenter.cpp `ApplyTemplate`: `!m_content.IsNull()` guards the default
/// content).
#[test]
fn null_content_creates_no_implicit_text_block() {
    let control = ContentControl::create();
    let _root = load(&control);
    let presenter = Control::template_root(&control).expect("template");
    assert!(ContentPresenter::child(&presenter).is_none());
    assert!(!ContentPresenter::has_generated_text_block(&presenter));
    assert!(ContentControl::content_template_root(&control).is_none());
}

thread_local! {
    static CHANGES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn describe(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Str(text) => text.to_string(),
        Value::Object(_) => "object".into(),
        other => format!("{other:?}"),
    }
}

fn record(kind: &str, old: &Value, new: &Value) {
    let entry = format!("{kind}:{}->{}", describe(old), describe(new));
    CHANGES.with(|changes| changes.borrow_mut().push(entry));
}

fn on_content_changed(_: &Strong<DependencyObject>, old: &Value, new: &Value) {
    record("Content", old, new);
}

fn on_content_template_changed(_: &Strong<DependencyObject>, old: &Value, new: &Value) {
    record("ContentTemplate", old, new);
}

fn on_content_template_selector_changed(_: &Strong<DependencyObject>, old: &Value, new: &Value) {
    record("ContentTemplateSelector", old, new);
}

static RECORDING_OVERRIDES: ContentControlOverrides = ContentControlOverrides {
    on_content_changed: Some(on_content_changed),
    on_content_template_changed: Some(on_content_template_changed),
    on_content_template_selector_changed: Some(on_content_template_selector_changed),
};

static RECORDING_CONTENT_CONTROL: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CONTENTCONTROL),
    base: Some(ContentControl::class_vtable()),
    validate_set: ContentControl::class_vtable().validate_set,
    for_each_child: ContentControl::class_vtable().for_each_child,
    overrides: Some(&RECORDING_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `OnContentChanged`/`OnContentTemplateChanged`/`OnContentTemplateSelectorChanged` run with the
/// old and new values after the base logic (ContentControl_Partial.cpp `OnPropertyChanged2`).
#[test]
fn content_control_overridables_receive_old_and_new_values() {
    CHANGES.with(|changes| changes.borrow_mut().clear());
    let control = Control::create_derived(TypeIndex(TYPE_CONTENTCONTROL), &RECORDING_CONTENT_CONTROL);
    ContentControl::set_content(&control, text("a")).expect("Content");
    ContentControl::set_content(&control, text("b")).expect("Content");
    let template = DataTemplate::create(TemplateFactory::new(border_recipe));
    ContentControl::set_content_template(&control, Some(&template)).expect("ContentTemplate");
    let selector = uno_element::DataTemplateSelector::create();
    control
        .set_value(
            PropertyIndex(PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR),
            Value::Object(selector),
        )
        .expect("ContentTemplateSelector");
    ContentControl::set_content_template(&control, None).expect("ContentTemplate");
    assert_eq!(
        CHANGES.with(|changes| changes.borrow().clone()),
        vec![
            "Content:null->a",
            "Content:a->b",
            "ContentTemplate:null->object",
            "ContentTemplateSelector:null->object",
            "ContentTemplate:object->null",
        ]
    );
    assert!(ContentControl::content(&control) == text("b"), "the base logic still ran");
}

// ---------------------------------------------------------------------------------------------
// Task 2: ContentControl, ContentPresenter and UserControl rows.
// ---------------------------------------------------------------------------------------------

fn set(element: &DependencyObject, property: u32, value: Value) {
    element.set_value(PropertyIndex(property), value).expect("set_value");
}

fn sized(element: &Strong<DependencyObject>, width: f64, height: f64) -> Strong<DependencyObject> {
    set(element, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(width));
    set(element, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(height));
    element.clone()
}

fn append(panel: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    support::append_child(panel, child);
}

/// Every visual descendant of `element`, pre-order.
fn descendants(element: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    let mut out = Vec::new();
    for index in 0..VisualTreeHelper::get_children_count(element) as i32 {
        if let Some(child) = VisualTreeHelper::get_child(element, index) {
            out.push(child.clone());
            out.extend(descendants(&child));
        }
    }
    out
}

fn first_text_block(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    descendants(element)
        .into_iter()
        .find(|child| child.type_index() == TypeIndex(TYPE_TEXTBLOCK))
}

fn same(value: &Value, object: &Strong<DependencyObject>) -> bool {
    matches!(value, Value::Object(found) if found.ptr_eq(object))
}

/// A view-model with fixed fields (the Uno tests' POCO view models).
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

fn bind(target: &Strong<DependencyObject>, property: u32, path: Option<&str>) {
    let binding = match path {
        Some(path) => Binding::with_path(path),
        None => Binding::create(),
    };
    uno_binding::set_binding(target, PropertyIndex(property), &binding);
}

/// `<DataTemplate><TextBlock Text="{Binding}"/></DataTemplate>`.
fn bound_text_template(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let text_block = TextBlock::create();
    bind(&text_block, PROP_TEXTBLOCK_TEXT, None);
    text_block
}

fn presenter_with_bound_text() -> Strong<DependencyObject> {
    ContentPresenter::create()
}

fn set_bound_text_template(presenter: &Strong<DependencyObject>) {
    let template = DataTemplate::create(TemplateFactory::new(bound_text_template));
    ContentPresenter::set_content_template(presenter, Some(&template)).expect("ContentTemplate");
}

/// The text of the TextBlock a presenter realised from its `ContentTemplate` (Uno's
/// `FindName("...")` into the DataTemplate is an Uno-only walk; WinUI names in a DataTemplate
/// live in the template's own namescope).
fn presented_text(presenter: &DependencyObject) -> String {
    let child = ContentPresenter::child(presenter).expect("realised template root");
    text_of(&child)
}

// Given_ContentControl.cs

/// `When_SelfLoading`: Grid, StackPanel, Border and ContentPresenter each load at 200x200.
#[test]
fn when_self_loading() {
    for element in [Grid::create(), StackPanel::create(), Border::create(), ContentPresenter::create()] {
        let element = sized(&element, 200.0, 200.0);
        let _root = load(&element);
        let size = UIElement::render_size(&element);
        assert_eq!((size.width, size.height), (200.0, 200.0));
    }
}

/// `<DataTemplate><Grid DataContext="{Binding SignIn}"><TextBlock Text="{Binding UserName}"/>
/// </Grid></DataTemplate>` (TestsResources.xaml:291-295).
fn data_context_binding_template(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let grid = Grid::create();
    bind(&grid, PROP_FRAMEWORKELEMENT_DATACONTEXT, Some("SignIn"));
    let text_block = TextBlock::create();
    bind(&text_block, PROP_TEXTBLOCK_TEXT, Some("UserName"));
    append(&grid, &text_block);
    grid
}

/// `When_Binding_Within_Control_Template`.
#[test]
fn when_binding_within_control_template() {
    let control = ContentControl::create();
    let template = DataTemplate::create(TemplateFactory::new(data_context_binding_template));
    ContentControl::set_content_template(&control, Some(&template)).expect("ContentTemplate");
    bind(&control, PROP_CONTENTCONTROL_CONTENT, None);
    let grid = Grid::create();
    let sign_in = Model::value(&[("UserName", text("Steve"))]);
    set(&grid, PROP_FRAMEWORKELEMENT_DATACONTEXT, Model::value(&[("SignIn", sign_in)]));
    append(&grid, &control);
    let _root = load(&grid);

    let text_block = first_text_block(&grid).expect("TextBlock");
    assert_eq!(text_of(&text_block), "Steve");
}

/// `When_Default_ContentAlignment_Is_Center`: Control's content alignments default to Center.
#[test]
fn when_default_content_alignment_is_center() {
    let control = ContentControl::create();
    assert!(control.get_value(PropertyIndex(PROP_CONTROL_HORIZONTALCONTENTALIGNMENT)) == Value::Enum(1));
    assert!(control.get_value(PropertyIndex(PROP_CONTROL_VERTICALCONTENTALIGNMENT)) == Value::Enum(1));
}

/// `When_No_Template_Then_Content_Is_Hosted_By_ContentPresenter`.
#[test]
fn when_no_template_then_content_is_hosted_by_content_presenter() {
    let content = sized(&Border::create(), 50.0, 50.0);
    let control = ContentControl::create();
    ContentControl::set_content(&control, Value::Object(content.clone())).expect("Content");
    let _root = load(&control);

    let presenter = VisualTreeHelper::get_child(&control, 0).expect("visual child");
    assert!(is_assignable_from(
        TypeIndex(uno_meta::tables::TYPE_CONTENTPRESENTER),
        presenter.type_index()
    ));
    assert!(same(&ContentPresenter::content(&presenter), &content));
}

/// `<DataTemplate><Border x:Name="TemplateRoot" Width="50" Height="50"/></DataTemplate>`.
fn named_border_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let border = sized(&Border::create(), 50.0, 50.0);
    set(&border, PROP_FRAMEWORKELEMENT_NAME, text("TemplateRoot"));
    cx.register_name("TemplateRoot", &border).expect("x:Name");
    border
}

fn templated_content_control() -> Strong<DependencyObject> {
    let control = ContentControl::create();
    ContentControl::set_content(&control, text("Asd")).expect("Content");
    let template = DataTemplate::create(TemplateFactory::new(named_border_template));
    ContentControl::set_content_template(&control, Some(&template)).expect("ContentTemplate");
    control
}

/// `When_ContentTemplate_Then_ContentTemplateRoot_Is_Reported_By_Presenter`.
#[test]
fn when_content_template_then_content_template_root_is_reported_by_presenter() {
    let control = templated_content_control();
    let _root = load(&control);

    let presenter = VisualTreeHelper::get_child(&control, 0).expect("presenter");
    let root = ContentControl::content_template_root(&control).expect("ContentTemplateRoot");
    assert!(VisualTreeHelper::get_child(&presenter, 0).is_some_and(|child| child.ptr_eq(&root)));
    assert!(root.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME)) == text("TemplateRoot"));
}

/// `When_ContentTemplate_Cleared_Then_ContentTemplateRoot_Is_Cleared`.
#[test]
fn when_content_template_cleared_then_content_template_root_is_cleared() {
    let control = templated_content_control();
    let root = load(&control);
    let template_root = ContentControl::content_template_root(&control).expect("root");
    assert_eq!(template_root.type_index(), TypeIndex(TYPE_BORDER));

    ContentControl::set_content_template(&control, None).expect("clear ContentTemplate");
    root.layout().expect("layout");
    let after = ContentControl::content_template_root(&control).expect("root");
    assert_ne!(after.type_index(), TypeIndex(TYPE_BORDER), "no stale Border root");
    assert!(after.type_index() == TypeIndex(TYPE_TEXTBLOCK), "string content falls back to the implicit TextBlock");
}

// Given_ContentPresenter.cs (ContentPresenter_Content_DataContext page)

/// `When_Content_Presenter_Empty`: with null content ApplyTemplate drops the presenter's local
/// DataContext (`SetDataContext`), so the template inherits the parent's null DataContext; a
/// later local DataContext reaches the template.
#[test]
fn when_content_presenter_empty() {
    let panel = StackPanel::create();
    set(&panel, PROP_FRAMEWORKELEMENT_DATACONTEXT, Value::Null);
    let presenter = presenter_with_bound_text();
    set(&presenter, PROP_FRAMEWORKELEMENT_DATACONTEXT, text("42"));
    set_bound_text_template(&presenter);
    append(&panel, &presenter);
    let _root = load(&panel);
    assert_eq!(presented_text(&presenter), "");

    set(&presenter, PROP_FRAMEWORKELEMENT_DATACONTEXT, text("43"));
    assert_eq!(presented_text(&presenter), "43");
}

/// `When_Content_Presenter_Priority`: the latest of DataContext or Content wins.
#[test]
fn when_content_presenter_priority() {
    let panel = StackPanel::create();
    set(&panel, PROP_FRAMEWORKELEMENT_DATACONTEXT, Value::Null);
    let presenter = presenter_with_bound_text();
    set(&presenter, PROP_FRAMEWORKELEMENT_DATACONTEXT, text("42"));
    ContentPresenter::set_content(&presenter, text("43")).expect("Content");
    set_bound_text_template(&presenter);
    append(&panel, &presenter);
    let _root = load(&panel);
    assert_eq!(presented_text(&presenter), "43");

    set(&presenter, PROP_FRAMEWORKELEMENT_DATACONTEXT, text("44"));
    assert_eq!(presented_text(&presenter), "44");
    ContentPresenter::set_content(&presenter, text("45")).expect("Content");
    assert_eq!(presented_text(&presenter), "45");
    set(&presenter, PROP_FRAMEWORKELEMENT_DATACONTEXT, text("46"));
    assert_eq!(presented_text(&presenter), "46");
}

/// `When_Content_Presenter_SameValue`: setting Content also sets the same value as the
/// presenter's DataContext, visible through an ElementName binding.
#[test]
fn when_content_presenter_same_value() {
    let page = UserControl::create();
    let panel = StackPanel::create();
    set(&panel, PROP_FRAMEWORKELEMENT_DATACONTEXT, Value::Null);
    let presenter = ContentPresenter::create();
    ContentPresenter::set_content(&presenter, text("42")).expect("Content");
    let template = DataTemplate::create(TemplateFactory::new(border_recipe));
    ContentPresenter::set_content_template(&presenter, Some(&template)).expect("ContentTemplate");
    append(&panel, &presenter);
    let same_value = TextBlock::create();
    append(&panel, &same_value);
    UserControl::set_content(&page, Value::Object(panel.clone())).expect("Content");
    uno_props::namescope::register_name(&page, "MyContentPresenter", &presenter).expect("x:Name");
    let binding = Binding::with_path("DataContext");
    Binding::set_element_name(&binding, "MyContentPresenter").expect("ElementName");
    uno_binding::set_binding(&same_value, PropertyIndex(PROP_TEXTBLOCK_TEXT), &binding);
    let _root = load(&page);

    assert_eq!(text_of(&same_value), "42");
}

/// The Grid > ContentPresenter(DataContext="DataContext2", ContentTemplate) block shared by
/// `When_Content_Presenter_Inheritance` and `When_Content_Presenter_SameValue_Changing`.
fn inheritance_block() -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    let grid = Grid::create();
    set(&grid, PROP_FRAMEWORKELEMENT_DATACONTEXT, text("DataContext"));
    let presenter = presenter_with_bound_text();
    set(&presenter, PROP_FRAMEWORKELEMENT_DATACONTEXT, text("DataContext2"));
    set_bound_text_template(&presenter);
    append(&grid, &presenter);
    (grid, presenter)
}

/// `When_Content_Presenter_Inheritance`: the inherited DataContext wins over the initial local
/// one; once the local DataContext is set again it wins for good.
#[test]
fn when_content_presenter_inheritance() {
    let (grid, presenter) = inheritance_block();
    let _root = load(&grid);
    assert_eq!(presented_text(&presenter), "DataContext");

    set(&grid, PROP_FRAMEWORKELEMENT_DATACONTEXT, text("46"));
    assert_eq!(presented_text(&presenter), "46");
    set(&grid, PROP_FRAMEWORKELEMENT_DATACONTEXT, text("47"));
    assert_eq!(presented_text(&presenter), "47");
    set(&presenter, PROP_FRAMEWORKELEMENT_DATACONTEXT, text("48"));
    assert_eq!(presented_text(&presenter), "48");
    set(&grid, PROP_FRAMEWORKELEMENT_DATACONTEXT, text("49"));
    assert_eq!(presented_text(&presenter), "48");
}

/// `When_Content_Presenter_SameValue_Changing`.
#[test]
fn when_content_presenter_same_value_changing() {
    let (grid, presenter) = inheritance_block();
    let _root = load(&grid);
    assert_eq!(presented_text(&presenter), "DataContext");
}

/// `When_Content_Presenter_Null_Content_Changed`: the inherited DataContext wins over a null
/// Content.
#[test]
fn when_content_presenter_null_content_changed() {
    let grid = Grid::create();
    set(&grid, PROP_FRAMEWORKELEMENT_DATACONTEXT, text("42"));
    let presenter = presenter_with_bound_text();
    ContentPresenter::set_content(&presenter, Value::Null).expect("Content");
    set_bound_text_template(&presenter);
    append(&grid, &presenter);
    let _root = load(&grid);
    assert_eq!(presented_text(&presenter), "42");
}

// Given_ContentPresenter.cs (ContentPresenter_ContentBindings page)

/// `<ContentPresenter/>`.
fn raw_presenter(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    ContentPresenter::create()
}

/// `<ContentPresenter Content="{Binding}"/>` (also the Button ControlTemplate body).
fn bound_presenter(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let presenter = ContentPresenter::create();
    bind(&presenter, PROP_CONTENTPRESENTER_CONTENT, None);
    presenter
}

fn hosted(element: &DependencyObject) -> Option<Strong<DependencyObject>> {
    ContentPresenter::child(element)
}

fn data_context(element: &DependencyObject) -> Value {
    element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT))
}

/// Five of the six elements of `When_ContentPresenter_ContentBindingNonPath`'s page: `{Binding}`
/// content on presenters directly, in a ContentControl's DataTemplate and in a Button's
/// explicit ControlTemplate, asserted against the WinAppSdk reference tree recorded in the
/// upstream test (the implicit text of a host object is its type name here; the projection
/// supplies `ToString`). The sixth element, a ControlTemplate presenter with
/// `Content="{Binding Text}"`, keeps the row awaiting (see its inventory disposition).
#[test]
fn content_binding_elements_without_path_match_the_winappsdk_tree() {
    let page = Page::create();
    let panel = StackPanel::create();
    let test_data = Model::value(&[("Text", text("lalala~"))]);
    set(&page, PROP_FRAMEWORKELEMENT_DATACONTEXT, test_data.clone());

    let cp_binding = ContentPresenter::create();
    bind(&cp_binding, PROP_CONTENTPRESENTER_CONTENT, None);
    let cp_some_path = ContentPresenter::create();
    bind(&cp_some_path, PROP_CONTENTPRESENTER_CONTENT, Some("SomePath"));
    let cc_raw = ContentControl::create();
    bind(&cc_raw, PROP_CONTENTCONTROL_CONTENT, None);
    let raw = DataTemplate::create(TemplateFactory::new(raw_presenter));
    ContentControl::set_content_template(&cc_raw, Some(&raw)).expect("ContentTemplate");
    let cc_bound = ContentControl::create();
    bind(&cc_bound, PROP_CONTENTCONTROL_CONTENT, None);
    let bound = DataTemplate::create(TemplateFactory::new(bound_presenter));
    ContentControl::set_content_template(&cc_bound, Some(&bound)).expect("ContentTemplate");
    let button = Button::create();
    bind(&button, PROP_CONTENTCONTROL_CONTENT, None);
    let control_template =
        ControlTemplate::create_for_target(TypeIndex(TYPE_BUTTON), TemplateFactory::new(bound_presenter));
    set(&button, PROP_CONTROL_TEMPLATE, Value::Object(control_template));
    for child in [&cp_binding, &cp_some_path, &cc_raw, &cc_bound, &button] {
        append(&panel, child);
    }
    UserControl::set_content(&page, Value::Object(panel.clone())).expect("Page.Content");
    let _root = load(&page);

    // ContentPresenter#CP_Content_Binding: DC=TestData, Content=TestData, an implicit TextBlock.
    assert!(data_context(&cp_binding) == test_data);
    assert!(ContentPresenter::content(&cp_binding) == test_data);
    assert!(ContentPresenter::has_generated_text_block(&cp_binding));
    // ContentPresenter#CP_Content_Binding_SomePath: DC=TestData, Content=null, no child.
    assert!(data_context(&cp_some_path) == test_data);
    assert!(ContentPresenter::content(&cp_some_path) == Value::Null);
    assert!(hosted(&cp_some_path).is_none());
    // ContentControl#CC_ContentTemplate_RawCP > ContentPresenter (DC=TestData, Content=TestData)
    // > ContentPresenter (DC=TestData, Content=null).
    let outer = Control::template_root(&cc_raw).expect("template presenter");
    assert!(data_context(&outer) == test_data);
    assert!(ContentPresenter::content(&outer) == test_data);
    let inner = hosted(&outer).expect("DataTemplate root");
    assert!(data_context(&inner) == test_data);
    assert!(ContentPresenter::content(&inner) == Value::Null);
    assert!(hosted(&inner).is_none());
    // ContentControl#CP_ContentTemplate_CPContentBinding > ContentPresenter > ContentPresenter
    // (Content=TestData) > TextBlock.
    let outer = Control::template_root(&cc_bound).expect("template presenter");
    let inner = hosted(&outer).expect("DataTemplate root");
    assert!(data_context(&inner) == test_data);
    assert!(ContentPresenter::content(&inner) == test_data);
    assert!(ContentPresenter::has_generated_text_block(&inner));
    // Button#Button_ControlTemplate_CPContentBinding > ContentPresenter (DC=TestData,
    // Content=TestData) > TextBlock.
    let presenter = Control::template_root(&button).expect("ControlTemplate root");
    assert!(data_context(&presenter) == test_data);
    assert!(ContentPresenter::content(&presenter) == test_data);
    assert!(ContentPresenter::has_generated_text_block(&presenter));
}

// Given_UserControl.cs (runtime)

/// `When_Inheritance_Then_Matches_WinUI_Hierarchy`.
#[test]
fn when_inheritance_then_matches_win_ui_hierarchy() {
    let user_control = UserControl::create();
    assert!(is_assignable_from(TypeIndex(TYPE_CONTROL), user_control.type_index()));
    assert!(!is_assignable_from(TypeIndex(TYPE_CONTENTCONTROL), user_control.type_index()));
    let page = Page::create();
    assert!(is_assignable_from(TypeIndex(TYPE_USERCONTROL), page.type_index()));
    assert!(is_assignable_from(TypeIndex(TYPE_CONTROL), page.type_index()));
    assert!(!is_assignable_from(TypeIndex(TYPE_CONTENTCONTROL), page.type_index()));
    assert_eq!(page.type_index(), TypeIndex(TYPE_PAGE));
}

/// `When_ContentProperty_Then_Typed_UIElement`.
#[test]
fn when_content_property_then_typed_uielement() {
    let info = property_info(PropertyIndex(PROP_USERCONTROL_CONTENT)).expect("UserControl.Content");
    assert_eq!(info.value_type(), TYPE_UIELEMENT);
    let user_control = UserControl::create();
    assert!(UserControl::set_content(&user_control, text("not a UIElement")).is_err());
}

/// `When_Content_Set_Then_Hosted_Without_ContentPresenter`.
#[test]
fn when_content_set_then_hosted_without_content_presenter() {
    let child = sized(&Border::create(), 100.0, 50.0);
    let user_control = UserControl::create();
    UserControl::set_content(&user_control, Value::Object(child.clone())).expect("Content");
    let _root = load(&user_control);

    assert_eq!(VisualTreeHelper::get_children_count(&user_control), 1);
    assert!(VisualTreeHelper::get_child(&user_control, 0).is_some_and(|c| c.ptr_eq(&child)));
    let size = UIElement::render_size(&child);
    assert_eq!((size.width, size.height), (100.0, 50.0));
}

/// `When_Content_Reassigned_Then_Child_Swapped`.
#[test]
fn when_content_reassigned_then_child_swapped() {
    let first = sized(&Border::create(), 100.0, 50.0);
    let second = sized(&Border::create(), 80.0, 40.0);
    let user_control = UserControl::create();
    UserControl::set_content(&user_control, Value::Object(first.clone())).expect("Content");
    let root = load(&user_control);
    assert!(VisualTreeHelper::get_child(&user_control, 0).is_some_and(|c| c.ptr_eq(&first)));

    UserControl::set_content(&user_control, Value::Object(second.clone())).expect("Content");
    root.layout().expect("layout");
    assert_eq!(VisualTreeHelper::get_children_count(&user_control), 1);
    assert!(VisualTreeHelper::get_child(&user_control, 0).is_some_and(|c| c.ptr_eq(&second)));
    assert!(first.parent().is_none(), "the old child is detached");

    UserControl::set_content(&user_control, Value::Null).expect("Content");
    root.layout().expect("layout");
    assert_eq!(VisualTreeHelper::get_children_count(&user_control), 0);
}

/// `When_DataContext_Then_Flows_Through_Visual_Tree`.
#[test]
fn when_data_context_then_flows_through_visual_tree() {
    let text_block = TextBlock::create();
    bind(&text_block, PROP_TEXTBLOCK_TEXT, None);
    let user_control = UserControl::create();
    UserControl::set_content(&user_control, Value::Object(text_block.clone())).expect("Content");
    set(&user_control, PROP_FRAMEWORKELEMENT_DATACONTEXT, text("hello"));
    let _root = load(&user_control);

    assert!(data_context(&text_block) == text("hello"));
    assert_eq!(text_of(&text_block), "hello");
}

// Given_UserControl.cs (unit)

thread_local! {
    static MY_PROPERTY_CHANGED: Cell<u32> = const { Cell::new(0) };
}

fn on_my_property_changed(_: &DependencyObject, _: &PropertyChange) {
    MY_PROPERTY_CHANGED.with(|count| count.set(count.get() + 1));
}

/// `When_UserControl_TopLevel_Binding`: an attached property bound with `{Binding}` on the root
/// of a nested UserControl follows the page's DataContext, changing once.
#[test]
fn when_user_control_top_level_binding() {
    let owner = register_type(
        "Uno.Element.ContentControlTests.UserControl_TopLevelBinding_AttachedProperty",
        TypeIndex(TYPE_DEPENDENCYOBJECT),
    )
    .expect("owner type");
    let my_property = DependencyProperty::register(
        owner,
        "MyProperty",
        VALUE_KIND_I32,
        PropertyMetadata {
            default: Value::I32(0),
            changed: Some(on_my_property_changed),
            ..PropertyMetadata::default()
        },
        PROP_FLAG_ATTACHED,
    )
    .expect("MyProperty");

    let page = Page::create();
    let grid = Grid::create();
    let uc01 = UserControl::create();
    uno_binding::set_binding(&uc01, my_property, &Binding::create());
    append(&grid, &uc01);
    UserControl::set_content(&page, Value::Object(grid.clone())).expect("Page.Content");
    let _root = load(&page);

    assert_eq!(MY_PROPERTY_CHANGED.with(Cell::get), 0);
    assert!(uc01.get_value(my_property) == Value::I32(0));

    set(&page, PROP_FRAMEWORKELEMENT_DATACONTEXT, Value::I32(42));
    assert_eq!(MY_PROPERTY_CHANGED.with(Cell::get), 1);
    assert!(uc01.get_value(my_property) == Value::I32(42));
}
