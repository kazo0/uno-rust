//! Content-control tests (CTRL-01, CTRL-04): `ContentControl`, `ContentPresenter`,
//! `UserControl`, `Border`, `Viewbox` and the `Control` carry-overs.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ContentControl.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/ContentPresenter.cpp
//!   winui@14364e6c src/dxaml/xcp/dxaml/lib/ContentControl_Partial.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentPresenter.cs
//!
//! Written from the WinUI sources first; ported Uno rows keep their names (snake_case). Uno's
//! XAML test pages become code-built trees, `FindName` into a DataTemplate (an Uno-only walk)
//! becomes the presenter's hosted child, and `UITestHelper.Load` becomes a `TestRoot` layout.

mod support;

use std::cell::RefCell;
use std::rc::Rc;

use support::TestRoot;
use uno_base::Strong;
use uno_element::automation::{FrameworkElementAutomationPeer, window_root_children};
use uno_element::{
    Border, ContentControl, ContentControlOverrides, ContentPresenter, Control, DataTemplate,
    Panel, TemplateContext, TemplateFactory, TextBlock,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{PROP_CONTENTCONTROL_CONTENTTEMPLATESELECTOR, TYPE_CONTENTCONTROL, TYPE_PANEL};
use uno_props::{ClassVTable, DependencyObject, Value};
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
