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
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentPresenter.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_ContentControl.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_DataTemplate.cs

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
    PROP_BORDER_CHILD, PROP_CONTROL_HORIZONTALCONTENTALIGNMENT, PROP_CONTROL_PADDING,
    PROP_CONTROL_TEMPLATE, PROP_CONTROL_VERTICALCONTENTALIGNMENT,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_RESOURCES, PROP_FRAMEWORKELEMENT_STYLE,
    PROP_FRAMEWORKELEMENT_TAG, PROP_FRAMEWORKELEMENT_WIDTH, TYPE_BORDER,
    TYPE_CONTENTCONTROL, TYPE_CONTENTPRESENTER,
};
use uno_props::diagnostics::{DiagnosticKind, set_strict, take_records};
use uno_props::{
    BaseSource, ClassVTable, DependencyObject, LocalValue, PropertyError, StructValue, Value,
};
use uno_styling::{ResourceDictionary, ResourceKey, ResourceScope, Setter, SetterBaseCollection, Style};
use uno_types::{SizeF, Thickness};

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

// --- Task 2: TemplateBinding, the ContentControl default template, definition scope ----------

fn thickness(value: f64) -> Value {
    Value::Struct(StructValue::Thickness(Thickness {
        left: value,
        top: value,
        right: value,
        bottom: value,
    }))
}

/// `<ContentPresenter x:Name="Presenter" Margin="{TemplateBinding Padding}"/>`
fn presenter_bound_to_padding(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let presenter = ContentPresenter::create();
    cx.register_name("Presenter", &presenter).expect("register");
    cx.template_bind(
        &presenter,
        PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN),
        PropertyIndex(PROP_CONTROL_PADDING),
    );
    presenter
}

fn padding_bound_control() -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    let control = ContentControl::create();
    let template = ControlTemplate::create(TemplateFactory::new(presenter_bound_to_padding));
    Control::set_template(&control, Some(&template)).expect("Template");
    control
        .set_value(PropertyIndex(PROP_CONTROL_PADDING), thickness(4.0))
        .expect("Padding");
    Control::apply_template(&control).expect("apply");
    let presenter = Control::get_template_child(&control, "Presenter").expect("presenter");
    (control, presenter)
}

#[test]
fn template_binding_flow_follows_the_templated_parent() {
    let (control, presenter) = padding_bound_control();
    let margin = PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN);
    assert_eq!(presenter.get_value(margin), thickness(4.0), "initial value pushed on apply");
    assert_eq!(presenter.read_local_value(margin), LocalValue::TemplateBound);

    control
        .set_value(PropertyIndex(PROP_CONTROL_PADDING), thickness(9.0))
        .expect("Padding");
    assert_eq!(presenter.get_value(margin), thickness(9.0), "a Padding change moves the Margin");
    control
        .clear_value(PropertyIndex(PROP_CONTROL_PADDING))
        .expect("clear Padding");
    assert_eq!(presenter.get_value(margin), thickness(0.0), "a cleared source flows too");
}

#[test]
fn template_binding_local_set_stops_the_binding() {
    let (control, presenter) = padding_bound_control();
    let margin = PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN);
    presenter.set_value(margin, thickness(1.0)).expect("local Margin");
    assert_ne!(presenter.read_local_value(margin), LocalValue::TemplateBound);

    control
        .set_value(PropertyIndex(PROP_CONTROL_PADDING), thickness(20.0))
        .expect("Padding");
    assert_eq!(
        presenter.get_value(margin),
        thickness(1.0),
        "an explicit local set stops the TemplateBinding"
    );
}

/// A style-level `{ThemeResource}` on a template-bound property (the NavigationViewItemPresenter
/// style's `Foreground` under the item template's `{TemplateBinding Foreground}`) is not a local
/// write: the binding keeps following the templated parent (`RemoveTemplateBinding` runs only on
/// a local set or clear).
#[test]
fn template_binding_survives_a_style_level_theme_resource() {
    let (control, presenter) = padding_bound_control();
    let margin = PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN);
    uno_styling::theme_resource::set_theme_resource(&presenter, margin, "AnyKey", BaseSource::Style);
    assert_eq!(presenter.read_local_value(margin), LocalValue::TemplateBound);

    control
        .set_value(PropertyIndex(PROP_CONTROL_PADDING), thickness(7.0))
        .expect("Padding");
    assert_eq!(presenter.get_value(margin), thickness(7.0), "the TemplateBinding still flows");
}

#[test]
fn template_binding_unresolved_records_strict_diagnostic() {
    fn bound_to_off_type(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let root = Border::create();
        // ContentPresenter.Content is not a property of a ContentControl.
        cx.template_bind(
            &root,
            PropertyIndex(PROP_FRAMEWORKELEMENT_TAG),
            PropertyIndex(uno_meta::tables::PROP_CONTENTPRESENTER_CONTENT),
        );
        root
    }
    let control = ContentControl::create();
    let template = ControlTemplate::create(TemplateFactory::new(bound_to_off_type));
    Control::set_template(&control, Some(&template)).expect("Template");
    take_records();
    set_strict(true);
    assert_eq!(Control::apply_template(&control), Ok(true), "permissive: the template applies");
    set_strict(false);
    let records = take_records();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].kind, DiagnosticKind::TemplateBindingUnresolved);
}

/// T-04-28: a source-change push whose target hook writes the templated parent again re-enters
/// without a borrow panic, and an `OnApplyTemplate` hook may set properties on the control.
#[test]
fn template_binding_reentrant_source_writes() {
    static REENTRANT_VTABLE: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_CONTENTCONTROL),
        base: Some(ContentControl::class_vtable()),
        on_apply_template: Some(set_padding_on_apply),
        ..ClassVTable::EMPTY
    };
    fn set_padding_on_apply(control: &Strong<DependencyObject>) {
        control
            .set_value(PropertyIndex(PROP_CONTROL_PADDING), thickness(7.0))
            .expect("Padding from OnApplyTemplate");
    }
    let type_index =
        register_type(&unique_name("Reentrant"), TypeIndex(TYPE_CONTENTCONTROL)).expect("type");
    let control = Control::create_derived(type_index, &REENTRANT_VTABLE);
    let template = ControlTemplate::create(TemplateFactory::new(presenter_bound_to_padding));
    Control::set_template(&control, Some(&template)).expect("Template");
    Control::apply_template(&control).expect("apply");
    let presenter = Control::get_template_child(&control, "Presenter").unwrap();
    assert_eq!(
        presenter.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN)),
        thickness(7.0),
        "OnApplyTemplate runs after the bindings attach and its writes flow"
    );
}

#[test]
fn style_setter_template_binding_attaches_to_a_template_member() {
    fn styled_presenter(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let presenter = ContentPresenter::create();
        cx.register_name("Presenter", &presenter).expect("register");
        let style = Style::create_for_target(TypeIndex(TYPE_CONTENTPRESENTER));
        let setter = Setter::create_with(
            PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN),
            Value::Object(uno_element::TemplateBinding::create(PropertyIndex(PROP_CONTROL_PADDING))),
        );
        SetterBaseCollection::add(&Style::setters(&style), &setter).expect("setter");
        presenter
            .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_STYLE), Value::Object(style))
            .expect("Style");
        presenter
    }
    let control = ContentControl::create();
    control
        .set_value(PropertyIndex(PROP_CONTROL_PADDING), thickness(3.0))
        .expect("Padding");
    let template = ControlTemplate::create(TemplateFactory::new(styled_presenter));
    Control::set_template(&control, Some(&template)).expect("Template");
    Control::apply_template(&control).expect("apply");
    let presenter = Control::get_template_child(&control, "Presenter").unwrap();
    let margin = PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN);
    assert_eq!(presenter.get_value(margin), thickness(3.0));
    control
        .set_value(PropertyIndex(PROP_CONTROL_PADDING), thickness(6.0))
        .expect("Padding");
    assert_eq!(presenter.get_value(margin), thickness(6.0), "the setter's TemplateBinding flows");
}

#[test]
fn content_shows_through_default_template() {
    let control = ContentControl::create();
    let content = Border::create();
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    ContentControl::set_content(&control, Value::Object(content.clone())).expect("Content");
    assert!(content.parent().is_some_and(|p| p.ptr_eq(&control)), "logical child before the template");

    let root = TestRoot::new(window(), 1.0);
    root.set_content(&control);
    assert_eq!(
        control.base_value_source(PropertyIndex(PROP_CONTROL_TEMPLATE)),
        BaseSource::BuiltInStyle,
        "the default style supplies the Template"
    );
    assert_eq!(
        control.get_value(PropertyIndex(PROP_CONTROL_HORIZONTALCONTENTALIGNMENT)),
        Value::Enum(0),
        "HorizontalContentAlignment=Left"
    );
    assert_eq!(
        control.get_value(PropertyIndex(PROP_CONTROL_VERTICALCONTENTALIGNMENT)),
        Value::Enum(0),
        "VerticalContentAlignment=Top"
    );
    root.layout().expect("layout");

    let presenter = Control::template_root(&control).expect("default template applied");
    assert_eq!(presenter.type_index(), TypeIndex(TYPE_CONTENTPRESENTER));
    assert!(ContentPresenter::content(&presenter) == Value::Object(content.clone()));
    assert!(
        content.parent().is_some_and(|p| p.ptr_eq(&presenter)),
        "the presenter hosts the content"
    );
    assert_eq!(
        presenter.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT)),
        Value::Enum(0),
        "HorizontalAlignment = {{TemplateBinding HorizontalContentAlignment}}"
    );
    assert_eq!(UIElement::desired_size(&control), SizeF { width: 50.0, height: 30.0 });
    assert_eq!(UIElement::render_size(&content), SizeF { width: 50.0, height: 30.0 });
    assert!(uno_element::is_live(&content));

    // Replacing the content goes through the TemplateBinding to the presenter.
    let next = Border::create();
    ContentControl::set_content(&control, Value::Object(next.clone())).expect("Content");
    assert!(next.parent().is_some_and(|p| p.ptr_eq(&presenter)));
    assert!(content.parent().is_none(), "the old content is released by the presenter");
    assert!(!uno_element::is_live(&content));
    assert!(uno_element::is_live(&next));

    // Padding flows into the presenter's Margin.
    control
        .set_value(PropertyIndex(PROP_CONTROL_PADDING), thickness(5.0))
        .expect("Padding");
    assert_eq!(
        presenter.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN)),
        thickness(5.0)
    );
}

#[test]
fn content_string_shows_through_default_template() {
    let control = ContentControl::create();
    ContentControl::set_content(&control, Value::Str("Hello".into())).expect("Content");
    let root = TestRoot::new(window(), 1.0);
    root.set_content(&control);
    root.layout().expect("layout");
    let presenter = Control::template_root(&control).expect("template");
    assert!(ContentPresenter::has_generated_text_block(&presenter));
}

/// `<ControlTemplate TargetType="ContentControl"><ContentPresenter/></ControlTemplate>`
fn bare_presenter(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    ContentPresenter::create()
}

/// Ported from `Given_ContentPresenter.When_Implicit_Content_Then_First_Measure_Includes_It`.
#[test]
fn when_implicit_content_then_first_measure_includes_it() {
    let control = ContentControl::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_CONTENTCONTROL),
        TemplateFactory::new(bare_presenter),
    );
    Control::set_template(&control, Some(&template)).expect("Template");
    let content = Border::create();
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    ContentControl::set_content(&control, Value::Object(content)).expect("Content");

    UIElement::measure(&control, SizeF { width: 200.0, height: 200.0 });
    assert_eq!(UIElement::desired_size(&control), SizeF { width: 50.0, height: 30.0 });
}

/// Ported from `Given_ContentPresenter.When_Implicit_Content_Binding_Presented_On_First_Measure`
/// (uno#25920): the implicit Content binding is presented by the first measure, before load.
#[test]
fn when_implicit_content_binding_presented_on_first_measure() {
    let control = ContentControl::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_CONTENTCONTROL),
        TemplateFactory::new(bare_presenter),
    );
    Control::set_template(&control, Some(&template)).expect("Template");
    let content = Border::create();
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    support::set_f64(&content, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    ContentControl::set_content(&control, Value::Object(content)).expect("Content");

    UIElement::measure(&control, SizeF { width: 200.0, height: 200.0 });
    assert!(!uno_element::is_live(&control), "not loaded");
    assert_eq!(UIElement::desired_size(&control), SizeF { width: 40.0, height: 50.0 });
    let presenter = Control::template_root(&control).unwrap();
    assert_eq!(
        presenter.read_local_value(PropertyIndex(uno_meta::tables::PROP_CONTENTPRESENTER_CONTENT)),
        LocalValue::TemplateBound,
        "the presenter's Content is implicitly template-bound"
    );
}

/// A template member resolves resources in the scope where the template was defined, and an
/// element outside the template does not see that scope.
#[test]
fn definition_scope_resources_resolve_for_template_parts() {
    fn reads_scoped_resource(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let root = Border::create();
        cx.register_name("Root", &root).expect("register");
        let value = cx
            .lookup_resource(&root, &ResourceKey::string("TemplateOnlyKey"))
            .unwrap_or(Value::Null);
        root.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), value)
            .expect("Tag");
        root
    }
    let definition = ResourceDictionary::create();
    ResourceDictionary::insert(
        &definition,
        ResourceKey::string("TemplateOnlyKey"),
        Value::Str("from definition scope".into()),
    );
    let template = ControlTemplate::create_with_scope(
        None,
        TemplateFactory::new(reads_scoped_resource),
        ResourceScope::from_dictionary(definition),
    );
    let control = ContentControl::create();
    Control::set_template(&control, Some(&template)).expect("Template");
    Control::apply_template(&control).expect("apply");
    let part = Control::get_template_child(&control, "Root").unwrap();
    assert_eq!(
        part.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        Value::Str("from definition scope".into())
    );

    let outside = Border::create();
    assert_eq!(
        uno_styling::lookup(
            &outside,
            &ResourceKey::string("TemplateOnlyKey"),
            uno_props::Theme::Light,
            false
        ),
        None,
        "the definition scope is not visible outside the template"
    );
    // The templated parent's own Resources are not consulted past it either way.
    assert_eq!(
        control.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_RESOURCES)),
        Value::Null
    );
}

// --- Task 3: DataTemplate / ItemsPanelTemplate objects and the TemplateSettings mechanism ----

fn named_border_in_grid(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = uno_element::Grid::create();
    let inner = Border::create();
    cx.register_name("Inner", &inner).expect("register Inner");
    support::append_child(&root, &inner);
    root
}

#[test]
fn data_template_load_content_builds_a_fresh_tree_each_call() {
    let template = uno_element::DataTemplate::create(TemplateFactory::new(named_border_in_grid));
    let first = uno_element::DataTemplate::load_content(&template).expect("content");
    let second = uno_element::DataTemplate::load_content(&template).expect("content");
    assert!(!first.ptr_eq(&second), "LoadContent creates a new instance per call");
    assert!(first.parent().is_none() && second.parent().is_none());

    // Names live in a namescope owned by each root, with no templated parent.
    let inner_first = uno_element::FrameworkElement::find_name(&first, "Inner").expect("Inner");
    let inner_second = uno_element::FrameworkElement::find_name(&second, "Inner").expect("Inner");
    assert!(!inner_first.ptr_eq(&inner_second));
    assert!(inner_first.parent().is_some_and(|p| p.ptr_eq(&first)));
    assert!(uno_props::namescope::templated_parent(&inner_first).is_none());

    let empty = uno_element::activate("Microsoft.UI.Xaml.DataTemplate").expect("activate");
    assert!(uno_element::DataTemplate::load_content(&empty).is_none(), "no recipe, no content");
}

#[test]
fn data_template_template_binding_has_no_templated_parent() {
    fn bound(cx: &mut TemplateContext) -> Strong<DependencyObject> {
        let root = Border::create();
        cx.template_bind(
            &root,
            PropertyIndex(PROP_FRAMEWORKELEMENT_TAG),
            PropertyIndex(PROP_CONTROL_PADDING),
        );
        root
    }
    let template = uno_element::DataTemplate::create(TemplateFactory::new(bound));
    take_records();
    set_strict(true);
    let root = uno_element::DataTemplate::load_content(&template).expect("content");
    set_strict(false);
    assert_eq!(root.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)), Value::Null);
    let records = take_records();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].kind, DiagnosticKind::TemplateBindingUnresolved);
}

#[test]
fn items_panel_template_loads_a_childless_panel() {
    use uno_element::{ItemsPanelTemplate, ItemsPanelTemplateError};
    let owner = ContentControl::create();

    let default = uno_element::activate("Microsoft.UI.Xaml.Controls.ItemsPanelTemplate").unwrap();
    let panel = ItemsPanelTemplate::load_content(&default, &owner).expect("default panel");
    assert_eq!(panel.type_index(), TypeIndex(uno_meta::tables::TYPE_STACKPANEL), "StackPanel");
    assert!(uno_props::namescope::templated_parent(&panel).is_some_and(|tp| tp.ptr_eq(&owner)));

    fn grid(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
        uno_element::Grid::create()
    }
    let template = ItemsPanelTemplate::create(TemplateFactory::new(grid));
    let panel = ItemsPanelTemplate::load_content(&template, &owner).expect("grid");
    assert_eq!(panel.type_index(), TypeIndex(uno_meta::tables::TYPE_GRID));

    fn not_a_panel(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
        Border::create()
    }
    let template = ItemsPanelTemplate::create(TemplateFactory::new(not_a_panel));
    assert_eq!(
        ItemsPanelTemplate::load_content(&template, &owner).err(),
        Some(ItemsPanelTemplateError::InvalidPanel)
    );

    let template = ItemsPanelTemplate::create(TemplateFactory::new(named_border_in_grid));
    assert_eq!(
        ItemsPanelTemplate::load_content(&template, &owner).err(),
        Some(ItemsPanelTemplateError::PanelHasChildren)
    );
}

/// A ToolTip-typed test control fills its `TemplateSettings` in `OnApplyTemplate` (as WinUI's
/// controls do), and a template part binds `TemplateSettings.FromHorizontalOffset` with
/// `RelativeSource TemplatedParent`.
static SETTINGS_CONTROL_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(uno_meta::tables::TYPE_TOOLTIP),
    base: Some(ContentControl::class_vtable()),
    on_apply_template: Some(fill_template_settings),
    ..ClassVTable::EMPTY
};

fn fill_template_settings(control: &Strong<DependencyObject>) {
    let settings = uno_element::ToolTipTemplateSettings::create();
    uno_element::ToolTipTemplateSettings::set_from_horizontal_offset(&settings, 12.0).unwrap();
    uno_element::ToolTipTemplateSettings::set_from_vertical_offset(&settings, -4.0).unwrap();
    control
        .set_value_internal(
            PropertyIndex(uno_meta::tables::PROP_TOOLTIP_TEMPLATESETTINGS),
            Value::Object(settings),
        )
        .expect("TemplateSettings");
}

fn settings_bound_border(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("Root", &root).expect("register");
    bind_to_templated_parent(&root, PROP_FRAMEWORKELEMENT_TAG, "TemplateSettings.FromHorizontalOffset");
    root
}

/// `{Binding path, RelativeSource={RelativeSource TemplatedParent}}`.
fn bind_to_templated_parent(target: &Strong<DependencyObject>, property: u32, path: &str) {
    let binding = uno_binding::Binding::with_path(path);
    uno_binding::Binding::set_relative_source(
        &binding,
        &uno_binding::RelativeSource::create(uno_binding::RelativeSourceMode::TemplatedParent),
    )
    .expect("RelativeSource");
    uno_binding::set_binding(target, PropertyIndex(property), &binding);
}

#[test]
fn template_settings_bind_through_templated_parent() {
    use uno_element::ToolTipTemplateSettings;
    use uno_meta::tables::{
        PROP_TOOLTIP_TEMPLATESETTINGS, PROP_TOOLTIPTEMPLATESETTINGS_FROMHORIZONTALOFFSET,
    };
    let control = Control::create_derived(TypeIndex(uno_meta::tables::TYPE_TOOLTIP), &SETTINGS_CONTROL_VTABLE);
    let template = ControlTemplate::create(TemplateFactory::new(settings_bound_border));
    Control::set_template(&control, Some(&template)).expect("Template");
    let root = TestRoot::new(window(), 1.0);
    root.set_content(&control);
    root.layout().expect("layout");

    let part = Control::get_template_child(&control, "Root").expect("Root");
    assert_eq!(
        part.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)),
        Value::F64(12.0),
        "TemplateSettings.FromHorizontalOffset flows through RelativeSource TemplatedParent"
    );

    let Value::Object(settings) = control.get_value(PropertyIndex(PROP_TOOLTIP_TEMPLATESETTINGS))
    else {
        panic!("TemplateSettings is set");
    };
    assert_eq!(ToolTipTemplateSettings::from_vertical_offset(&settings), -4.0);

    // The values are read-only for app code ...
    assert_eq!(
        settings.set_value(
            PropertyIndex(PROP_TOOLTIPTEMPLATESETTINGS_FROMHORIZONTALOFFSET),
            Value::F64(1.0)
        ),
        Err(PropertyError::ReadOnly)
    );
    assert_eq!(
        control.set_value(PropertyIndex(PROP_TOOLTIP_TEMPLATESETTINGS), Value::Null),
        Err(PropertyError::ReadOnly)
    );
    // ... and the owning control's internal write notifies the binding.
    ToolTipTemplateSettings::set_from_horizontal_offset(&settings, 30.0).unwrap();
    assert_eq!(part.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)), Value::F64(30.0));
}

// ---- Timelines of a template that are bound to the control (ANIM-03) ----

thread_local! {
    /// How `bound_timelines_root` builds: the group has a name, the theme animation is in the
    /// storyboard of a transition.
    static BOUND_TIMELINES: Cell<(bool, bool)> = const { Cell::new((true, false)) };
}

/// The state "Moved" has a theme animation, a `DoubleAnimation` and a key frame, each with a value
/// that is bound to the `Tag` of the control. "Normal" is empty.
fn bound_timelines_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    use uno_anim::{DiscreteDoubleKeyFrame, DoubleAnimation, DoubleAnimationUsingKeyFrames, Storyboard};
    use uno_element::{
        RepositionThemeAnimation, VisualState, VisualStateGroup, VisualStateManager, VisualTransition,
    };
    use uno_meta::tables::*;
    use uno_types::Duration;

    let (named, in_transition) = BOUND_TIMELINES.get();
    let root = Border::create();
    cx.register_name("Root", &root).expect("register");
    // `To` starts from here: from Auto (NaN) there is no way to a number.
    support::set_f64(&root, PROP_FRAMEWORKELEMENT_WIDTH, 5.0);

    let reposition = RepositionThemeAnimation::create();
    reposition
        .set_value(PropertyIndex(PROP_REPOSITIONTHEMEANIMATION_TARGETNAME), Value::Str("Root".into()))
        .expect("TargetName");
    bind_to_templated_parent(&reposition, PROP_REPOSITIONTHEMEANIMATION_FROMHORIZONTALOFFSET, "Tag");

    let to = DoubleAnimation::create();
    to.set_value(PropertyIndex(PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION), Value::Bool(true))
        .expect("EnableDependentAnimation");
    to.set_value(
        PropertyIndex(PROP_TIMELINE_DURATION),
        Value::Struct(StructValue::Duration(Duration::TimeSpan(0))),
    )
    .expect("Duration");
    Storyboard::set_target_name(&to, "Root").expect("TargetName");
    Storyboard::set_target_property(&to, "Width").expect("TargetProperty");
    bind_to_templated_parent(&to, PROP_DOUBLEANIMATION_TO, "Tag");

    let key_frames = DoubleAnimationUsingKeyFrames::create();
    key_frames
        .set_value(
            PropertyIndex(PROP_DOUBLEANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION),
            Value::Bool(true),
        )
        .expect("EnableDependentAnimation");
    Storyboard::set_target_name(&key_frames, "Root").expect("TargetName");
    Storyboard::set_target_property(&key_frames, "Height").expect("TargetProperty");
    let frame = DiscreteDoubleKeyFrame::create();
    bind_to_templated_parent(&frame, PROP_DOUBLEKEYFRAME_VALUE, "Tag");
    let frames = DoubleAnimationUsingKeyFrames::key_frames(&key_frames).expect("KeyFrames");
    uno_anim::key_frame_collection::add(&frames, &frame).expect("frame");

    let group = VisualStateGroup::create_named("States");
    let moved = VisualState::create_named("Moved");
    let storyboard = Storyboard::create();
    if in_transition {
        let transition = VisualTransition::create_between(None, Some("Moved"));
        let own = Storyboard::create();
        Storyboard::add_child(&own, &reposition).expect("child");
        VisualTransition::set_storyboard(&transition, Some(&own)).expect("Storyboard");
        VisualStateGroup::add_transition(&group, &transition).expect("transition");
    } else {
        Storyboard::add_child(&storyboard, &reposition).expect("child");
    }
    Storyboard::add_child(&storyboard, &to).expect("child");
    Storyboard::add_child(&storyboard, &key_frames).expect("child");
    VisualState::set_storyboard(&moved, Some(&storyboard)).expect("Storyboard");
    VisualStateGroup::add_state(&group, &VisualState::create_named("Normal")).expect("Normal");
    VisualStateGroup::add_state(&group, &moved).expect("Moved");
    if named {
        cx.register_name("States", &group).expect("register");
    }
    VisualStateManager::set_visual_state_groups(&root, &[group]).expect("groups");
    root
}

/// A control with the template, and its template root.
fn control_with_bound_timelines(tag: f64) -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    let control = ContentControl::create();
    control.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), Value::F64(tag)).expect("Tag");
    let template = ControlTemplate::create(TemplateFactory::new(bound_timelines_root));
    Control::set_template(&control, Some(&template)).expect("Template");
    Control::apply_template(&control).expect("apply");
    let root = Control::get_template_child(&control, "Root").expect("Root");
    (control, root)
}

/// The way that the hidden transform of `element` moves it.
fn moved_by(element: &Strong<DependencyObject>) -> Value {
    let transform = uno_element::theme_layer::transform(element);
    transform.get_value(PropertyIndex(uno_meta::tables::PROP_COMPOSITETRANSFORM_TRANSLATEX))
}

#[test]
fn timelines_of_a_template_have_the_values_of_their_control() {
    use uno_element::VisualStateManager;
    let tick_ms = |ms: u64| uno_anim::time_manager::tick(ms * 1_000_000);
    for (named, in_transition) in [(true, false), (true, true), (false, false), (false, true)] {
        let what = format!("group with a name: {named}, in a transition: {in_transition}");
        BOUND_TIMELINES.set((named, in_transition));
        let first = control_with_bound_timelines(30.0);
        let second = control_with_bound_timelines(40.0);
        for (start, tags) in [(0, [30.0, 40.0]), (1000, [70.0, 40.0])] {
            let controls = [&first, &second].into_iter().zip(tags);
            for ((control, _), tag) in controls.clone() {
                assert!(VisualStateManager::go_to_state(control, "Normal", false));
                control.set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG), Value::F64(tag)).expect("Tag");
                assert!(VisualStateManager::go_to_state(control, "Moved", true));
            }
            for ((_, root), tag) in controls.clone() {
                assert_eq!(moved_by(root), Value::F64(tag), "{what}: the offset at the start");
            }
            for ms in [0, 250, 266, 282] {
                tick_ms(start + ms);
            }
            for ((_, root), tag) in controls {
                assert_eq!(moved_by(root), Value::F64(0.0), "{what}: at rest");
                for property in [PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH] {
                    let value = root.get_value(PropertyIndex(property));
                    assert_eq!(value, Value::F64(tag), "{what}: property {property}");
                }
            }
        }
    }
}

/// An offset of 1e300 is finite, but not for the generators, which count in `f32`.
#[test]
fn an_offset_or_a_length_that_is_not_finite_counts_as_zero() {
    use uno_anim::{DynamicTimeline, Storyboard};
    use uno_element::{SplitOpenThemeAnimation, VisualStateManager};
    use uno_meta::tables::{
        PROP_SPLITOPENTHEMEANIMATION_OFFSETFROMCENTER, PROP_SPLITOPENTHEMEANIMATION_OPENEDLENGTH,
        PROP_SPLITOPENTHEMEANIMATION_OPENEDTARGET,
    };
    BOUND_TIMELINES.set((true, false));
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 1e300] {
        let (control, root) = control_with_bound_timelines(value);
        assert!(VisualStateManager::go_to_state(&control, "Moved", true));
        assert_eq!(moved_by(&root), Value::F64(0.0), "offset {value}");

        let split = SplitOpenThemeAnimation::create();
        split
            .set_value(PropertyIndex(PROP_SPLITOPENTHEMEANIMATION_OPENEDTARGET), Value::Object(root))
            .expect("OpenedTarget");
        let set = |property: u32, value: f64| {
            split.set_value(PropertyIndex(property), Value::F64(value)).expect("a number");
        };
        let children = || {
            let storyboard = DynamicTimeline::generate(&split, false).expect("generate");
            Storyboard::children(&storyboard).len()
        };
        set(PROP_SPLITOPENTHEMEANIMATION_OPENEDLENGTH, 100.0);
        set(PROP_SPLITOPENTHEMEANIMATION_OFFSETFROMCENTER, value);
        assert!(children() > 0, "it opens with a length");
        set(PROP_SPLITOPENTHEMEANIMATION_OPENEDLENGTH, value);
        assert_eq!(children(), 0, "length {value}: there is nothing to open");
    }
}
