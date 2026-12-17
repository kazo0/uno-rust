//! Templates built from code (TMPL-01/02/03): `TemplateFactory` recipes, lazy application on
//! the first measure with exactly-once `OnApplyTemplate`, `GetTemplateChild` by WinUI part
//! name, `TemplateBinding` flow, the ContentControl default template, and TemplateSettings.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/framework.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Control.cpp
//!   winui@14364e6c src/dxaml/xcp/core/core/elements/Template.cpp
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FrameworkTemplate.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_Control.cs

mod support;

use std::cell::Cell;

use support::TestRoot;
use uno_base::Strong;
use uno_element::{
    Border, ContentControl, ContentPresenter, Control, ControlTemplate, TemplateContext,
    TemplateFactory, UIElement,
};
use uno_meta::dynamic_metadata::register_type;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_CHILD, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH, TYPE_BORDER,
    TYPE_CONTENTCONTROL,
};
use uno_props::diagnostics::{DiagnosticKind, set_strict, take_records};
use uno_props::{ClassVTable, DependencyObject, PropertyError, Value};
use uno_types::SizeF;

thread_local! {
    static COUNTER: Cell<u32> = const { Cell::new(0) };
    static APPLY_COUNT: Cell<u32> = const { Cell::new(0) };
}

fn unique_name(prefix: &str) -> String {
    let n = COUNTER.with(|c| {
        let value = c.get();
        c.set(value + 1);
        value
    });
    format!("Uno.Element.TemplateTests.{prefix}.{n}")
}

fn window() -> SizeF {
    SizeF {
        width: 400.0,
        height: 300.0,
    }
}

/// A ContentControl subclass whose `OnApplyTemplate` override counts its calls.
static COUNTING_CONTROL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_CONTENTCONTROL),
    base: Some(ContentControl::class_vtable()),
    on_apply_template: Some(count_apply_template),
    ..ClassVTable::EMPTY
};

fn count_apply_template(_control: &Strong<DependencyObject>) {
    APPLY_COUNT.with(|count| count.set(count.get() + 1));
}

fn counting_control() -> Strong<DependencyObject> {
    let type_index =
        register_type(&unique_name("CountingControl"), TypeIndex(TYPE_CONTENTCONTROL)).expect("type");
    Control::create_derived(type_index, &COUNTING_CONTROL_VTABLE)
}

/// `<ControlTemplate><Border x:Name="RootBorder"><ContentPresenter/></Border></ControlTemplate>`
fn border_with_presenter(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("RootBorder", &root).expect("register RootBorder");
    let presenter = ContentPresenter::create();
    cx.register_name("ContentPresenter", &presenter)
        .expect("register ContentPresenter");
    root.set_value(PropertyIndex(PROP_BORDER_CHILD), Value::Object(presenter))
        .expect("Border.Child");
    root
}

fn border_template() -> Strong<DependencyObject> {
    ControlTemplate::create_for_target(
        TypeIndex(TYPE_CONTENTCONTROL),
        TemplateFactory::new(border_with_presenter),
    )
}

#[test]
fn on_apply_template_once_on_first_measure() {
    APPLY_COUNT.with(|count| count.set(0));
    let control = counting_control();
    Control::set_template(&control, Some(&border_template())).expect("Template");
    assert!(Control::template_root(&control).is_none(), "applied lazily, not on set");
    assert_eq!(APPLY_COUNT.with(Cell::get), 0);

    let root = TestRoot::new(window(), 1.0);
    root.set_content(&control);
    assert!(
        Control::template_root(&control).is_none(),
        "entering the live tree does not apply the template"
    );
    root.layout().expect("layout");

    let template_root = Control::template_root(&control).expect("template materialised on measure");
    assert_eq!(template_root.type_index(), TypeIndex(TYPE_BORDER));
    assert!(template_root.parent().is_some_and(|p| p.ptr_eq(&control)));
    assert!(uno_element::is_live(&template_root), "the template child entered the live tree");
    assert_eq!(APPLY_COUNT.with(Cell::get), 1, "OnApplyTemplate fired once");

    UIElement::invalidate_measure(&control);
    root.layout().expect("second layout");
    UIElement::invalidate_measure(&control);
    root.layout().expect("third layout");
    assert_eq!(APPLY_COUNT.with(Cell::get), 1, "OnApplyTemplate fires once across layouts");

    assert_eq!(
        Control::apply_template(&control),
        Ok(false),
        "an explicit ApplyTemplate after the first is a no-op"
    );
    assert_eq!(APPLY_COUNT.with(Cell::get), 1);
}

#[test]
fn get_template_child_returns_named_parts() {
    let control = counting_control();
    Control::set_template(&control, Some(&border_template())).expect("Template");
    assert!(
        Control::get_template_child(&control, "RootBorder").is_none(),
        "no parts before the template is applied"
    );
    assert_eq!(Control::apply_template(&control), Ok(true), "explicit ApplyTemplate applies");

    let border = Control::get_template_child(&control, "RootBorder").expect("RootBorder");
    assert!(border.ptr_eq(&Control::template_root(&control).unwrap()));
    let presenter = Control::get_template_child(&control, "ContentPresenter").expect("presenter");
    assert!(presenter.parent().is_some_and(|p| p.ptr_eq(&border)));
    assert!(
        uno_props::namescope::templated_parent(&presenter).is_some_and(|tp| tp.ptr_eq(&control)),
        "every instantiated member has the control as its templated parent"
    );

    // Part names are ordinal, case-sensitive (WinUI XSTRING_PTR_EQUALS).
    assert!(Control::get_template_child(&control, "rootborder").is_none());
    assert!(Control::get_template_child(&control, "Missing").is_none());
    assert!(Control::get_template_child(&control, "").is_none());
}

#[test]
fn get_template_child_missing_records_strict_diagnostic() {
    let control = counting_control();
    Control::set_template(&control, Some(&border_template())).expect("Template");
    Control::apply_template(&control).expect("apply");
    take_records();

    // Permissive: a miss returns None and records nothing.
    assert!(Control::get_template_child(&control, "PART_Missing").is_none());
    assert!(take_records().is_empty());

    set_strict(true);
    assert!(Control::get_template_child(&control, "PART_Missing").is_none());
    assert!(Control::get_template_child(&control, "").is_none());
    assert!(Control::get_template_child(&control, "RootBorder").is_some());
    set_strict(false);
    let records = take_records();
    assert_eq!(records.len(), 2, "one record per missing part, none for a hit");
    assert!(records.iter().all(|r| r.kind == DiagnosticKind::TemplatePartMissing));
    assert_eq!(records[0].key_or_path, "PART_Missing");
}

#[test]
fn first_measure_without_live_tree_applies_template() {
    let control = counting_control();
    Control::set_template(&control, Some(&border_template())).expect("Template");
    UIElement::measure(&control, window());
    assert!(Control::template_root(&control).is_some(), "Measure alone applies the template");
    assert!(!uno_element::is_live(&Control::template_root(&control).unwrap()));
}

#[test]
fn template_child_is_the_visual_child() {
    let control = counting_control();
    Control::set_template(&control, Some(&border_template())).expect("Template");
    assert_eq!(uno_element::VisualTreeHelper::get_children_count(&control), 0);
    Control::apply_template(&control).expect("apply");
    assert_eq!(uno_element::VisualTreeHelper::get_children_count(&control), 1);
    let child = uno_element::VisualTreeHelper::get_child(&control, 0).expect("child 0");
    assert!(child.ptr_eq(&Control::template_root(&control).unwrap()));
}

#[test]
fn template_measures_and_arranges_the_template_root() {
    fn sized_border(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let root = Border::create();
        let _ = cx.register_name("Root", &root);
        support::set_f64(&root, PROP_FRAMEWORKELEMENT_WIDTH, 120.0);
        support::set_f64(&root, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
        root
    }
    let control = counting_control();
    let template = ControlTemplate::create(TemplateFactory::new(sized_border));
    Control::set_template(&control, Some(&template)).expect("Template");
    let root = TestRoot::new(window(), 1.0);
    root.set_content(&control);
    root.layout().expect("layout");
    let border = Control::get_template_child(&control, "Root").unwrap();
    assert_eq!(UIElement::render_size(&border), SizeF { width: 120.0, height: 40.0 });
    assert_eq!(UIElement::desired_size(&control), SizeF { width: 120.0, height: 40.0 });
}

#[test]
fn target_type_mismatch_is_refused() {
    let control = counting_control();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_BORDER),
        TemplateFactory::new(border_with_presenter),
    );
    Control::set_template(&control, Some(&template)).expect("Template");
    assert_eq!(Control::apply_template(&control), Err(PropertyError::TypeMismatch));
    assert!(Control::template_root(&control).is_none());
}

/// A template whose root is a control of the same type with no local Template: the inner
/// control would apply the same template (inherited from the style) forever (framework.cpp
/// :1322-1347). Modelled with a recipe that puts the same template on its inner control
/// through a non-local base source.
#[test]
fn circular_template_chain_is_refused() {
    fn nested(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let inner = counting_control();
        let template = cx
            .ctx()
            .and_then(|ctx| ctx.downcast_ref::<TemplateHolder>())
            .and_then(|holder| holder.0.borrow().clone())
            .expect("template in ctx");
        inner
            .set_value_with_source(
                PropertyIndex(uno_meta::tables::PROP_CONTROL_TEMPLATE),
                Value::Object(template),
                uno_props::BaseSource::Style,
            )
            .expect("style-level Template");
        let _ = cx.register_name("Inner", &inner);
        inner
    }
    struct TemplateHolder(std::cell::RefCell<Option<Strong<DependencyObject>>>);
    let holder = std::rc::Rc::new(TemplateHolder(std::cell::RefCell::new(None)));
    let template = ControlTemplate::create(TemplateFactory::with_context(nested, holder.clone()));
    *holder.0.borrow_mut() = Some(template.clone());

    let outer = counting_control();
    outer
        .set_value_with_source(
            PropertyIndex(uno_meta::tables::PROP_CONTROL_TEMPLATE),
            Value::Object(template.clone()),
            uno_props::BaseSource::Style,
        )
        .expect("style-level Template");
    assert_eq!(Control::apply_template(&outer), Ok(true));
    let inner = Control::get_template_child(&outer, "Inner").expect("inner control");
    assert_eq!(
        Control::apply_template(&inner),
        Err(PropertyError::InvalidValue),
        "the inner control would instantiate the same template again"
    );
    // Break the Rc cycle template -> ctx -> template.
    holder.0.borrow_mut().take();
}

#[test]
fn template_change_reapplies_on_next_measure() {
    let control = counting_control();
    Control::set_template(&control, Some(&border_template())).expect("Template");
    Control::apply_template(&control).expect("apply");
    let first = Control::template_root(&control).unwrap();

    Control::set_template(&control, Some(&border_template())).expect("swap Template");
    assert!(Control::template_root(&control).is_none(), "the old template child is removed");
    assert!(first.parent().is_none());
    assert!(Control::get_template_child(&control, "RootBorder").is_none());
    UIElement::measure(&control, window());
    let second = Control::template_root(&control).expect("new template applied");
    assert!(!second.ptr_eq(&first));
}

#[test]
fn recipe_returning_parented_root_is_refused() {
    thread_local! {
        static SHARED: Strong<DependencyObject> = Border::create();
    }
    fn shared_root(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
        SHARED.with(Clone::clone)
    }
    let first = counting_control();
    let template = ControlTemplate::create(TemplateFactory::new(shared_root));
    Control::set_template(&first, Some(&template)).expect("Template");
    assert_eq!(Control::apply_template(&first), Ok(true));
    let second = counting_control();
    Control::set_template(&second, Some(&template)).expect("Template");
    assert_eq!(
        Control::apply_template(&second),
        Err(PropertyError::AlreadyParented),
        "a root already parented to another control is refused (T-04-29)"
    );
}
