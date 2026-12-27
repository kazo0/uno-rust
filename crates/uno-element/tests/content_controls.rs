//! Content-control tests (CTRL-01, CTRL-04): `ContentControl`, `ContentPresenter`,
//! `UserControl`, `Border`, `Viewbox` and the `Control` carry-overs.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ContentControl.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ContentPresenter.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ContentControl_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Control.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/UserControl_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/Control_Partial.cpp
//!   winui@14364e6c src/dxaml/xcp/core/input/InputServices.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentPresenter.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentControl.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_UserControl.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/Windows_UI_XAML_Controls/UserControlTests/Given_UserControl.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_UIElement.RightTappedUnhandled.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DependencyProperty.cs
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_VisualStateManager.cs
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
    ControlOverrides,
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

/// `<ContentPresenter Content="{Binding Text}"/>` (the Button ControlTemplate body of
/// `Button_ControlTemplate_CPContentBindingPath`).
fn text_path_presenter(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let presenter = ContentPresenter::create();
    bind(&presenter, PROP_CONTENTPRESENTER_CONTENT, Some("Text"));
    presenter
}

thread_local! {
    static DATA_CONTEXT_SETS: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn count_data_context(_: *mut c_void, _: *const DependencyObject, _: *const PropertyChange) {
    DATA_CONTEXT_SETS.with(|count| count.set(count.get() + 1));
}

/// `When_ContentPresenter_ContentBindingNonPath`: `{Binding}` content on presenters directly, in
/// a ContentControl's DataTemplate and in a Button's explicit ControlTemplate, and a
/// ControlTemplate presenter with `Content="{Binding Text}"`, asserted against the upstream
/// expected tree (the implicit text of a host object is its type name here; the projection
/// supplies `ToString`). The `{Binding Text}` presenter keeps the inherited DataContext (Uno
/// `ContentPresenter.OnContentChanged` does not push a DataContext-sourced binding's value into
/// DataContext), so its binding settles: a further layout pass sets no DataContext.
#[test]
fn when_content_presenter_content_binding_non_path() {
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
    let button_path = Button::create();
    bind(&button_path, PROP_CONTENTCONTROL_CONTENT, None);
    let path_template =
        ControlTemplate::create_for_target(TypeIndex(TYPE_BUTTON), TemplateFactory::new(text_path_presenter));
    set(&button_path, PROP_CONTROL_TEMPLATE, Value::Object(path_template));
    for child in [&cp_binding, &cp_some_path, &cc_raw, &cc_bound, &button, &button_path] {
        append(&panel, child);
    }
    UserControl::set_content(&page, Value::Object(panel.clone())).expect("Page.Content");
    let root = load(&page);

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
    // Button#Button_ControlTemplate_CPContentBindingPath (DC=TestData, Content=TestData) >
    // ContentPresenter (DC=TestData, Content='lalala~') > TextBlock (DC=TestData, 'lalala~').
    assert!(data_context(&button_path) == test_data);
    assert!(ContentControl::content(&button_path) == test_data);
    let presenter = Control::template_root(&button_path).expect("ControlTemplate root");
    assert!(data_context(&presenter) == test_data);
    assert!(ContentPresenter::content(&presenter) == text("lalala~"));
    let text_block = hosted(&presenter).expect("implicit TextBlock");
    assert!(ContentPresenter::has_generated_text_block(&presenter));
    assert!(data_context(&text_block) == test_data);
    assert_eq!(text_of(&text_block), "lalala~");

    // The binding has settled: another layout pass sets no DataContext on the presenter.
    let data_context_property = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);
    let token = presenter.register_property_changed_callback(
        data_context_property,
        count_data_context,
        std::ptr::null_mut(),
    );
    UIElement::invalidate_measure(&presenter);
    root.layout().expect("layout");
    root.layout().expect("layout");
    presenter.unregister_property_changed_callback(data_context_property, token);
    assert_eq!(DATA_CONTEXT_SETS.with(Cell::get), 0);
    assert!(ContentPresenter::content(&presenter) == text("lalala~"));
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

/// The page's DataContext as a view model with `MyItemsSource` and a writable `MyText`.
struct TextModel(RefCell<Value>);

impl BindableObject for TextModel {
    fn get(&self, name: &str) -> Result<Option<Value>, SourceError> {
        Ok(match name {
            "MyText" => Some(self.0.borrow().clone()),
            "MyItemsSource" => {
                let items = uno_element::ItemCollection::create();
                for item in ["Froot", "Veg"] {
                    uno_element::ItemCollection::append(&items, text(item));
                }
                Some(Value::Object(items))
            }
            _ => None,
        })
    }

    fn set(&self, _name: &str, value: Value) -> Result<(), SourceError> {
        *self.0.borrow_mut() = value;
        Ok(())
    }

    fn subscribe(&self, _name: &str, _callback: PropertyChangeFn, _ctx: *mut c_void) -> u64 {
        0
    }

    fn unsubscribe(&self, _name: &str, _token: u64) {}
}

thread_local! {
    static DATA_CONTEXT_CHANGED: Cell<u32> = const { Cell::new(0) };
    static ITEMS_SOURCE_CHANGED: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn count_data_context_changed(
    _: *mut c_void,
    _: &DependencyObject,
    _: &mut uno_props::RoutedEventArgs,
) {
    DATA_CONTEXT_CHANGED.set(DATA_CONTEXT_CHANGED.get() + 1);
}

extern "C" fn count_items_source(_: *mut c_void, _: *const DependencyObject, _: *const PropertyChange) {
    ITEMS_SOURCE_CHANGED.set(ITEMS_SOURCE_CHANGED.get() + 1);
}

/// Given_ContentControl.cs `When_Template_Applied_On_Loading_DataContext_Propagation`: the page
/// `Template_Loading_DataContext_Page` holds a ComboBox in a property of a Grid. A Button that is
/// made in code takes it as its content; the ComboBox gets the DataContext once.
#[test]
fn when_template_applied_on_loading_data_context_propagation() {
    use uno_element::dropdowns::combo_box::ComboBox;
    use uno_meta::tables::{PROP_ITEMSCONTROL_ITEMSSOURCE, PROP_SELECTOR_SELECTEDITEM};

    let applicator_type = register_type(
        "Uno.Element.ContentControlTests.BoundContentApplicator",
        TypeIndex(TYPE_DEPENDENCYOBJECT),
    )
    .expect("type");
    let pseudo_content = DependencyProperty::register(
        applicator_type,
        "PseudoContent",
        uno_meta::tables::VALUE_KIND_OBJECT,
        PropertyMetadata::default(),
        PROP_FLAG_ATTACHED,
    )
    .expect("PseudoContent");

    let combo = ComboBox::create();
    bind(&combo, PROP_ITEMSCONTROL_ITEMSSOURCE, Some("MyItemsSource"));
    let selected = Binding::with_path("MyText");
    Binding::set_mode(&selected, uno_binding::BindingMode::TwoWay).expect("Mode");
    uno_binding::set_binding(&combo, PropertyIndex(PROP_SELECTOR_SELECTEDITEM), &selected);
    let button_host = Grid::create();
    button_host.set_value(pseudo_content, Value::Object(combo.clone())).expect("PseudoContent");
    let panel = StackPanel::create();
    append(&panel, &button_host);
    let page = Page::create();
    UserControl::set_content(&page, Value::Object(panel)).expect("Page.Content");
    let model = Value::Object(ExternalObjectReference::wrap(Rc::new(TextModel(RefCell::new(text("Froot"))))));
    set(&page, PROP_FRAMEWORKELEMENT_DATACONTEXT, model);
    let root = load(&page);

    UIElement::add_handler(
        &combo,
        uno_element::EventIndex(uno_meta::tables::EVENT_FRAMEWORKELEMENT_DATACONTEXTCHANGED),
        count_data_context_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    combo.register_property_changed_callback(
        PropertyIndex(PROP_ITEMSCONTROL_ITEMSSOURCE),
        count_items_source,
        std::ptr::null_mut(),
    );

    // `SpawnButton`: the template of the button is applied when it is loaded.
    let button = Button::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_BUTTON),
        TemplateFactory::new(raw_presenter),
    );
    Control::set_template(&button, Some(&template)).expect("Template");
    ContentControl::set_content(&button, button_host.get_value(pseudo_content)).expect("Content");
    append(&button_host, &button);
    root.layout().expect("layout");
    root.pump();

    assert!(descendants(&page).iter().any(|element| element.ptr_eq(&combo)), "the page shows it");
    assert!(uno_element::selectors::selector::selected_item(&combo) == text("Froot"));
    assert_eq!(DATA_CONTEXT_CHANGED.get(), 1);
    assert_eq!(ITEMS_SOURCE_CHANGED.get(), 1);
}

// ---------------------------------------------------------------------------------------------
// Task 3: Control carry-overs (OnRightTappedUnhandled, IsTabStop metadata).
// ---------------------------------------------------------------------------------------------

thread_local! {
    /// (control, args) addresses of each OnRightTappedUnhandled call.
    static UNHANDLED_CALLS: RefCell<Vec<(usize, usize)>> = const { RefCell::new(Vec::new()) };
}

fn take_unhandled_calls() -> Vec<(usize, usize)> {
    UNHANDLED_CALLS.with(|calls| std::mem::take(&mut *calls.borrow_mut()))
}

fn address(object: &DependencyObject) -> usize {
    std::ptr::from_ref(object) as usize
}

fn record_unhandled(control: &Strong<DependencyObject>, args: &mut uno_element::RoutedEventArgs) {
    let entry = (address(control), std::ptr::from_mut(args) as usize);
    UNHANDLED_CALLS.with(|calls| calls.borrow_mut().push(entry));
}

/// `TestControl.OnRightTappedUnhandled`: records the call, then `base` (which does nothing).
fn test_control_unhandled(control: &Strong<DependencyObject>, args: &mut uno_element::RoutedEventArgs) {
    record_unhandled(control, args);
}

/// `HandlingTestControl.OnRightTappedUnhandled`: records the call and sets `Handled`.
fn handling_control_unhandled(control: &Strong<DependencyObject>, args: &mut uno_element::RoutedEventArgs) {
    record_unhandled(control, args);
    args.set_handled(true);
}

static TEST_CONTROL_OVERRIDES: ControlOverrides = ControlOverrides {
    on_right_tapped_unhandled: Some(test_control_unhandled),
};

static HANDLING_CONTROL_OVERRIDES: ControlOverrides = ControlOverrides {
    on_right_tapped_unhandled: Some(handling_control_unhandled),
};

/// `TestControl : Button` (the 06-09 minimal Button, used only as a plain Control).
static TEST_CONTROL: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BUTTON),
    base: Some(Button::class_vtable()),
    validate_set: Button::class_vtable().validate_set,
    for_each_child: Button::class_vtable().for_each_child,
    overrides: Some(&TEST_CONTROL_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// `HandlingTestControl : Button`.
static HANDLING_CONTROL: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_BUTTON),
    base: Some(Button::class_vtable()),
    validate_set: Button::class_vtable().validate_set,
    for_each_child: Button::class_vtable().for_each_child,
    overrides: Some(&HANDLING_CONTROL_OVERRIDES),
    ..ClassVTable::EMPTY
};

/// A ContentControl overriding OnRightTappedUnhandled, for the input-driven rows: its default
/// template hosts a hit-testable Border content.
static GESTURE_CONTROL: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CONTENTCONTROL),
    base: Some(ContentControl::class_vtable()),
    validate_set: ContentControl::class_vtable().validate_set,
    for_each_child: ContentControl::class_vtable().for_each_child,
    overrides: Some(&TEST_CONTROL_OVERRIDES),
    ..ClassVTable::EMPTY
};

fn test_control(vtable: &'static ClassVTable) -> Strong<DependencyObject> {
    let control = Control::create_derived(vtable.type_index, vtable);
    sized(&control, 100.0, 100.0)
}

fn new_args() -> uno_element::RoutedEventArgs {
    uno_element::RoutedEventArgs::new()
}

/// A loaded gesture control whose content is a 100x100 Border with a Background.
fn loaded_gesture_control() -> (TestRoot, Strong<DependencyObject>) {
    let control = test_control(&GESTURE_CONTROL);
    let content = sized(&Border::create(), 100.0, 100.0);
    set(
        &content,
        uno_meta::tables::PROP_BORDER_BACKGROUND,
        Value::Object(uno_props::SolidColorBrush::from_string("Red").expect("brush")),
    );
    ContentControl::set_content(&control, Value::Object(content)).expect("Content");
    set(&control, uno_meta::tables::PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&control, uno_meta::tables::PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
    let root = load(&control);
    (root, control)
}

fn right_click(root: &TestRoot, x: f64, y: f64) {
    use uno_host::input_event::{
        InputEvent, InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT,
        UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_PRIMARY, UNO_INPUT_FLAG_RIGHT_BUTTON,
    };
    let base = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
    for (kind, flags, ts) in [
        (InputKind::PointerDown, base | UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_RIGHT_BUTTON, 0),
        (InputKind::PointerUp, base, 1_000_000),
    ] {
        let event = InputEvent::new(kind, ts)
            .with_pointer(1, PointerDeviceKind::Mouse, x, y)
            .with_flags(flags);
        uno_element::window_input(&root.content_root(), &event).expect("input");
    }
}

extern "C" fn leave_right_tapped(_: *mut c_void, _: &DependencyObject, _: &mut uno_element::RoutedEventArgs) {}

extern "C" fn handle_right_tapped(_: *mut c_void, _: &DependencyObject, args: &mut uno_element::RoutedEventArgs) {
    args.set_handled(true);
}

const RIGHT_TAPPED: uno_element::EventIndex =
    uno_element::EventIndex(uno_meta::tables::EVENT_UIELEMENT_RIGHTTAPPED);

/// `When_RightTapped_Not_Handled_OnRightTappedUnhandled_Is_Called`: a right click whose
/// RightTapped no handler handles reaches the control's OnRightTappedUnhandled
/// (InputServices.cpp:2472-2475), with the RightTapped payload.
#[test]
fn when_right_tapped_not_handled_on_right_tapped_unhandled_is_called() {
    take_unhandled_calls();
    let (root, control) = loaded_gesture_control();
    UIElement::add_handler(&control, RIGHT_TAPPED, leave_right_tapped, std::ptr::null_mut(), None, false);
    right_click(&root, 50.0, 50.0);
    let calls = take_unhandled_calls();
    assert_eq!(calls.len(), 1, "OnRightTappedUnhandled runs once");
    assert_eq!(calls[0].0, address(&control));
}

/// `When_RightTapped_Handled_OnRightTappedUnhandled_Not_Called`: a handled RightTapped raises
/// no RightTappedUnhandled.
#[test]
fn when_right_tapped_handled_on_right_tapped_unhandled_not_called() {
    take_unhandled_calls();
    let (root, control) = loaded_gesture_control();
    UIElement::add_handler(&control, RIGHT_TAPPED, handle_right_tapped, std::ptr::null_mut(), None, false);
    right_click(&root, 50.0, 50.0);
    assert!(take_unhandled_calls().is_empty(), "a handled RightTapped stops the Unhandled event");
}

/// `When_OnRightTappedUnhandled_Sets_Handled_Bubbling_Stops`.
#[test]
fn when_on_right_tapped_unhandled_sets_handled_bubbling_stops() {
    take_unhandled_calls();
    let inner = test_control(&HANDLING_CONTROL);
    let outer = test_control(&TEST_CONTROL);
    let border = Border::create();
    Border::set_child(&border, Some(&inner)).expect("Child");
    let outer_border = Border::create();
    Border::set_child(&outer_border, Some(&border)).expect("Child");
    let panel = StackPanel::create();
    append(&panel, &outer);
    append(&panel, &outer_border);
    let _root = load(&panel);

    let mut args = new_args();
    Control::invoke_right_tapped_unhandled(&inner, &mut args);
    let calls = take_unhandled_calls();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].0, address(&inner), "inner control receives OnRightTappedUnhandled");
    assert!(args.handled(), "inner control sets Handled = true");
}

/// `When_OnRightTappedUnhandled_Does_Not_Handle_Bubbles_To_Parent`.
#[test]
fn when_on_right_tapped_unhandled_does_not_handle_bubbles_to_parent() {
    take_unhandled_calls();
    let inner = test_control(&TEST_CONTROL);
    let outer = test_control(&TEST_CONTROL);
    let _inner_root = load(&inner);
    let _outer_root = load(&outer);

    let mut args = new_args();
    Control::invoke_right_tapped_unhandled(&inner, &mut args);
    assert!(!args.handled(), "inner control does not set Handled");
    Control::invoke_right_tapped_unhandled(&outer, &mut args);
    let calls: Vec<usize> = take_unhandled_calls().into_iter().map(|(control, _)| control).collect();
    assert_eq!(calls, vec![address(&inner), address(&outer)]);
}

/// `When_InvokeRightTappedUnhandled_Called_Virtual_Method_Executes`.
#[test]
fn when_invoke_right_tapped_unhandled_called_virtual_method_executes() {
    take_unhandled_calls();
    let control = test_control(&TEST_CONTROL);
    let _root = load(&control);
    let mut args = new_args();
    let args_address = std::ptr::from_mut(&mut args) as usize;
    Control::invoke_right_tapped_unhandled(&control, &mut args);
    assert_eq!(
        take_unhandled_calls(),
        vec![(address(&control), args_address)],
        "the virtual method runs with the same args"
    );
}

// Given_DependencyProperty.cs

fn is_tab_stop_default(object: &DependencyObject) -> Value {
    object.default_value_for(PropertyIndex(uno_meta::tables::PROP_UIELEMENT_ISTABSTOP))
}

fn custom(name: &str, base: u32) -> Strong<DependencyObject> {
    let type_index = register_type(
        &format!("Uno.Element.ContentControlTests.{name}"),
        TypeIndex(base),
    )
    .expect("custom type");
    uno_element::activate_type(type_index).expect("instance")
}

/// `When_IsTabStop`: `IsTabStop` is true on a Control subclass, false on UserControl and its
/// subclass, and `GetMetadata(type).DefaultValue` reports the same per class.
#[test]
fn when_is_tab_stop() {
    let is_tab_stop = PropertyIndex(uno_meta::tables::PROP_UIELEMENT_ISTABSTOP);
    let custom_control = custom("CustomControl", TYPE_CONTROL);
    assert!(custom_control.get_value(is_tab_stop) == Value::Bool(true));
    let user_control = UserControl::create();
    assert!(user_control.get_value(is_tab_stop) == Value::Bool(false));
    let custom_user_control = custom("CustomUserControl", TYPE_USERCONTROL);
    assert!(custom_user_control.get_value(is_tab_stop) == Value::Bool(false));

    let ui_element = DependencyObject::with_type(TypeIndex(TYPE_UIELEMENT), UIElement::class_vtable());
    let framework_element = DependencyObject::with_type(
        TypeIndex(uno_meta::tables::TYPE_FRAMEWORKELEMENT),
        uno_element::FrameworkElement::class_vtable(),
    );
    let custom_fe = custom("CustomFE", uno_meta::tables::TYPE_FRAMEWORKELEMENT);
    let control = DependencyObject::with_type(TypeIndex(TYPE_CONTROL), Control::class_vtable());
    for (object, expected, what) in [
        (&ui_element, false, "UIElement"),
        (&framework_element, false, "FrameworkElement"),
        (&custom_fe, false, "CustomFE"),
        (&control, true, "Control"),
        (&custom_control, true, "CustomControl"),
        (&user_control, false, "UserControl"),
        (&custom_user_control, false, "CustomUserControl"),
    ] {
        assert!(is_tab_stop_default(object) == Value::Bool(expected), "{what} IsTabStop default");
    }
}

thread_local! {
    static VISIBILITY_CHANGES: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn count_visibility(_: *mut c_void, _: *const DependencyObject, _: *const PropertyChange) {
    VISIBILITY_CHANGES.with(|count| count.set(count.get() + 1));
}

/// `When_Unsubscribe_From_PropertyChanges`: an unregistered callback stops firing.
#[test]
fn when_unsubscribe_from_property_changes() {
    let element = UserControl::create();
    let visibility = PropertyIndex(uno_meta::tables::PROP_UIELEMENT_VISIBILITY);
    let token = element.register_property_changed_callback(visibility, count_visibility, std::ptr::null_mut());
    element.unregister_property_changed_callback(visibility, token);
    set(&element, uno_meta::tables::PROP_UIELEMENT_VISIBILITY, Value::Enum(1));
    assert_eq!(VISIBILITY_CHANGES.with(Cell::get), 0);
    assert!(element.get_value(visibility) == Value::Enum(1), "the element is collapsed");
}

// Given_VisualStateManager.cs rows hosted by a ContentControl / UserControl

fn state_setter(target: &str, value: Value) -> Strong<DependencyObject> {
    let setter = uno_styling::Setter::create();
    uno_styling::Setter::set_target(&setter, Some(Value::Str(target.into()))).expect("Target");
    uno_styling::Setter::set_value(&setter, value).expect("Value");
    setter
}

/// `When_Setter_Value_Equals_Inherited_Value_Setter_Still_Wins`: an active state setter whose
/// value is the very brush the target inherits keeps it after the inherited value changes.
#[test]
fn when_setter_value_equals_inherited_value_setter_still_wins() {
    let shared = uno_props::SolidColorBrush::from_string("Red").expect("brush");
    let host = UserControl::create();
    set(&host, uno_meta::tables::PROP_CONTROL_FOREGROUND, Value::Object(shared.clone()));
    let grid = Grid::create();
    let target = ContentControl::create();
    ContentControl::set_content(&target, text("Target")).expect("Content");
    append(&grid, &target);
    UserControl::set_content(&host, Value::Object(grid.clone())).expect("Content");
    uno_props::namescope::register_name(&host, "target", &target).expect("x:Name");

    let group = uno_element::VisualStateGroup::create();
    let state = uno_element::VisualState::create_named("Active");
    let trigger = uno_element::StateTrigger::create(false);
    uno_element::VisualState::add_state_trigger(&state, &trigger);
    uno_element::VisualState::add_setter(&state, &state_setter("target.Foreground", Value::Object(shared.clone())))
        .expect("setter");
    uno_element::VisualStateGroup::add_state(&group, &state).expect("state");
    uno_element::VisualStateManager::set_visual_state_groups(&grid, &[group]).expect("groups");
    let root = load(&host);

    let foreground = PropertyIndex(uno_meta::tables::PROP_CONTROL_FOREGROUND);
    assert!(same(&target.get_value(foreground), &shared), "the target inherits the shared brush");
    uno_element::StateTrigger::set_is_active(&trigger, true).expect("IsActive");
    root.pump();
    set(
        &host,
        uno_meta::tables::PROP_CONTROL_FOREGROUND,
        Value::Object(uno_props::SolidColorBrush::from_string("Blue").expect("brush")),
    );
    root.pump();
    assert!(
        same(&target.get_value(foreground), &shared),
        "the active setter keeps its value over the inherited one"
    );
}
