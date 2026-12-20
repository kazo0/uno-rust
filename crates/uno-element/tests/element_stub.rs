//! ElementStub suite (TMPL-06): the `Load` property materializes and dematerializes, entering
//! the live tree does not materialize, layout forwards to the stub's first child, and visual
//! tree walks skip stubs.

mod support;

use std::cell::Cell;

use uno_base::Strong;
use uno_element::element_stub::ElementStub;
use uno_element::{
    Border, StackPanel, TemplateContext, TemplateFactory, UIElement, UIElementCollection,
    VisualTreeHelper, Panel,
};
use uno_meta::tables::PROP_FRAMEWORKELEMENT_HEIGHT;
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

thread_local! {
    static BUILDS: Cell<u32> = const { Cell::new(0) };
}

/// A content builder that makes a 30-high Border and counts its runs.
fn build_border(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
    BUILDS.with(|builds| builds.set(builds.get() + 1));
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    border
}

fn builds() -> u32 {
    BUILDS.with(Cell::get)
}

/// Uno `NewStub() => new(() => new Border())`.
fn new_stub() -> Strong<DependencyObject> {
    ElementStub::create_with_builder(TemplateFactory::new(build_border))
}

fn add(panel: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    support::append_child(panel, child);
}

fn raw_child(panel: &DependencyObject, index: u32) -> Strong<DependencyObject> {
    match UIElementCollection::get_at(&Panel::children(panel).expect("panel"), index) {
        Ok(Value::Object(child)) => child,
        other => panic!("no child {index}: {other:?}"),
    }
}

#[test]
fn load_true_materializes_in_the_stubs_place() {
    let panel = StackPanel::create();
    let stub = new_stub();
    add(&panel, &stub);

    ElementStub::set_load(&stub, true);
    assert!(ElementStub::is_materialized(&stub));
    let content = ElementStub::content(&stub).expect("content");
    assert!(raw_child(&panel, 0).ptr_eq(&content), "the real element took the stub's index");
    assert!(stub.parent().is_none(), "the stub left the tree");
}

#[test]
fn load_false_dematerializes_back_to_the_stub() {
    let panel = StackPanel::create();
    let stub = new_stub();
    add(&panel, &stub);
    ElementStub::set_load(&stub, true);
    let content = ElementStub::content(&stub).expect("content");

    ElementStub::set_load(&stub, false);
    assert!(!ElementStub::is_materialized(&stub));
    assert!(raw_child(&panel, 0).ptr_eq(&stub), "the stub is back in its slot");
    assert!(content.parent().is_none(), "the real element left the tree");
}

#[test]
fn materialize_is_idempotent() {
    let panel = StackPanel::create();
    let stub = new_stub();
    add(&panel, &stub);
    let before = builds();

    let first = ElementStub::materialize(&stub).expect("materializes");
    let second = ElementStub::materialize(&stub).expect("still materialized");
    assert!(first.ptr_eq(&second));
    assert_eq!(builds() - before, 1, "the builder ran once");
}

/// 06-REVIEW WR-06: a stub that is a single-child host's content materializes in place and
/// dematerializes back (Uno `SwapViews` is not limited to Panel and Border).
#[test]
fn a_stub_as_content_control_or_user_control_content_materializes() {
    use uno_element::{ContentControl, UserControl};
    type Content = (fn(&DependencyObject) -> Value, fn(&DependencyObject, Value) -> Result<(), uno_props::PropertyError>);
    let hosts: [(Strong<DependencyObject>, Content); 2] = [
        (ContentControl::create(), (ContentControl::content, ContentControl::set_content)),
        (UserControl::create(), (UserControl::content, UserControl::set_content)),
    ];
    for (host, (get, set)) in hosts {
        let stub = new_stub();
        set(&host, Value::Object(stub.clone())).expect("stub as content");

        ElementStub::set_load(&stub, true);
        assert!(ElementStub::is_materialized(&stub));
        let content = ElementStub::content(&stub).expect("content");
        assert_eq!(get(&host), Value::Object(content.clone()), "the real element is the content");
        assert!(stub.parent().is_none(), "the stub left the tree");

        ElementStub::set_load(&stub, false);
        assert!(!ElementStub::is_materialized(&stub));
        assert_eq!(get(&host), Value::Object(stub.clone()), "the stub is the content again");
    }
}

#[test]
fn a_stub_without_a_parent_does_not_materialize() {
    let stub = new_stub();
    let before = builds();
    ElementStub::set_load(&stub, true);
    assert!(!ElementStub::is_materialized(&stub));
    assert_eq!(builds(), before, "nothing was built");
}

#[test]
fn entering_the_live_tree_does_not_materialize() {
    let root = support::TestRoot::new(SizeF { width: 100.0, height: 100.0 }, 1.0);
    let panel = StackPanel::create();
    let stub = new_stub();
    add(&panel, &stub);
    let before = builds();

    root.set_content(&panel);
    root.layout().expect("layout");
    root.pump();
    assert!(!ElementStub::is_materialized(&stub));
    assert_eq!(builds(), before, "entering and layout built nothing");
}

#[test]
fn an_unmaterialized_stub_takes_no_space_and_the_real_element_does() {
    let panel = StackPanel::create();
    let stub = new_stub();
    add(&panel, &stub);

    UIElement::measure(&stub, SizeF { width: 100.0, height: 100.0 });
    assert_eq!(UIElement::desired_size(&stub), SizeF::default(), "a stub with no child measures to zero");
    UIElement::measure(&panel, SizeF { width: 100.0, height: 100.0 });
    assert_eq!(UIElement::desired_size(&panel).height, 0.0);

    ElementStub::set_load(&stub, true);
    UIElement::measure(&panel, SizeF { width: 100.0, height: 100.0 });
    assert_eq!(UIElement::desired_size(&panel).height, 30.0, "the real element's height counts");
}

#[test]
fn visual_tree_helper_skips_stubs() {
    let panel = StackPanel::create();
    let a = Border::create();
    let stub = new_stub();
    add(&panel, &stub);
    add(&panel, &a);

    assert_eq!(VisualTreeHelper::get_children_count(&panel), 1);
    assert!(VisualTreeHelper::get_child(&panel, 0).expect("child").ptr_eq(&a));
    assert!(VisualTreeHelper::get_child(&panel, 1).is_none());
}

#[test]
fn a_materialized_stub_shows_its_real_element_to_visual_tree_helper() {
    let panel = StackPanel::create();
    let stub = new_stub();
    add(&panel, &stub);
    ElementStub::set_load(&stub, true);

    assert_eq!(VisualTreeHelper::get_children_count(&panel), 1);
    let child = VisualTreeHelper::get_child(&panel, 0).expect("child");
    assert!(!ElementStub::is_element_stub(&child));
    assert!(child.ptr_eq(&ElementStub::content(&stub).expect("content")));
}

// --- Deferred template parts (G1, 08-23) ----------------------------------------------------

/// The deferred part's content builder: as the XAML replay does, the real element takes the
/// name back from the stub in the templated parent's template namescope.
fn build_named_part(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    BUILDS.with(|builds| builds.set(builds.get() + 1));
    if let Some(owner) = cx.templated_parent().cloned() {
        uno_props::namescope::TemplateNamescope::new(&owner).unregister_name("Part");
    }
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    cx.register_name("Part", &border).expect("register the real part");
    border
}

/// A template whose root StackPanel holds `x:DeferLoadStrategy="Lazy"` part `Part`.
fn lazy_part_template_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let panel = StackPanel::create();
    let stub = ElementStub::create_with_builder(TemplateFactory::new(build_named_part));
    cx.register_name("Part", &stub).expect("register the stub");
    add(&panel, &stub);
    panel
}

/// A ContentControl with the lazy-part template applied.
fn control_with_lazy_part() -> Strong<DependencyObject> {
    use uno_element::{ContentControl, Control, ControlTemplate};
    use uno_meta::metadata_api::TypeIndex;
    let control = ContentControl::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(uno_meta::tables::TYPE_CONTENTCONTROL),
        TemplateFactory::new(lazy_part_template_root),
    );
    Control::set_template(&control, Some(&template)).expect("Template");
    assert_eq!(Control::apply_template(&control), Ok(true));
    control
}

/// WinUI `CControl::GetTemplateChild` -> `GetNamedObject` realizes a deferred element (Uno's
/// `GetTemplateChild` goes through `FindName`, which converts the `ElementStub`): the real part
/// is returned, takes the stub's slot, and a second lookup builds nothing.
#[test]
fn get_template_child_materializes_stub() {
    use uno_element::Control;
    let control = control_with_lazy_part();
    let root = Control::template_root(&control).expect("template root");
    let stub = raw_child(&root, 0);
    assert!(ElementStub::is_element_stub(&stub), "the part starts deferred");
    let before = builds();

    let part = Control::get_template_child(&control, "Part").expect("the part");
    assert!(!ElementStub::is_element_stub(&part), "the real element is returned");
    assert!(ElementStub::is_materialized(&stub));
    assert!(raw_child(&root, 0).ptr_eq(&part), "the real part took the stub's slot");
    assert!(
        uno_props::namescope::templated_parent(&part).is_some_and(|owner| owner.ptr_eq(&control)),
        "the realized part belongs to the template"
    );

    let again = Control::get_template_child(&control, "Part").expect("the part again");
    assert!(again.ptr_eq(&part));
    assert_eq!(builds() - before, 1, "the builder ran once");
}

/// `ConditionallyGetTemplatePartAndUpdateVisibility`: a hidden deferred part stays unrealized; a
/// visible one is realized and shown.
#[test]
fn conditionally_get_template_part_leaves_a_hidden_deferred_part_unrealized() {
    use uno_element::Control;
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::PROP_UIELEMENT_VISIBILITY;
    let control = control_with_lazy_part();
    let before = builds();
    assert!(Control::conditionally_get_template_part_and_update_visibility(&control, "Part", false).is_none());
    assert_eq!(builds(), before, "a hidden deferred part is not built");

    let part = Control::conditionally_get_template_part_and_update_visibility(&control, "Part", true).expect("part");
    assert!(!ElementStub::is_element_stub(&part));
    assert_eq!(part.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(0));
    let hidden = Control::conditionally_get_template_part_and_update_visibility(&control, "Part", false).expect("realized");
    assert!(hidden.ptr_eq(&part));
    assert_eq!(part.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)), Value::Enum(1));
}

/// The lazy-part template plus a named `Host` Border that later shows outside content.
fn lazy_part_and_host_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let panel = lazy_part_template_root(cx);
    let host = Border::create();
    cx.register_name("Host", &host).expect("register Host");
    add(&panel, &host);
    panel
}

/// Realizing a part after the template was applied marks only the realized members: outside
/// content an existing template member shows (a ContentPresenter's content, here a `Host`
/// Border's child) does not become a template member (the catalog SplitView `HCPaneBorder` case).
#[test]
fn realizing_a_part_late_does_not_adopt_outside_content() {
    use uno_element::{ContentControl, Control, ControlTemplate};
    use uno_meta::metadata_api::TypeIndex;
    let control = ContentControl::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(uno_meta::tables::TYPE_CONTENTCONTROL),
        TemplateFactory::new(lazy_part_and_host_root),
    );
    Control::set_template(&control, Some(&template)).expect("Template");
    assert_eq!(Control::apply_template(&control), Ok(true));
    let host = Control::get_template_child(&control, "Host").expect("Host");
    let outside = Border::create();
    Border::set_child(&host, Some(&outside)).expect("Child");

    let part = Control::get_template_child(&control, "Part").expect("Part");
    assert!(uno_props::namescope::templated_parent(&part).is_some_and(|owner| owner.ptr_eq(&control)));
    assert!(uno_props::namescope::templated_parent(&outside).is_none(), "outside content stays outside");
}

// --- Visual states realize deferred targets (G1, 08-23) ------------------------------------

/// A `To` opacity animation on `target_name`, as the Fluent Disabled storyboards write them.
fn opacity_to(target_name: &str, to: f64) -> Strong<DependencyObject> {
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::{PROP_DOUBLEANIMATION_TO, PROP_TIMELINE_DURATION};
    let animation = uno_anim::DoubleAnimation::create();
    animation.set_value(PropertyIndex(PROP_DOUBLEANIMATION_TO), Value::F64(to)).expect("To");
    animation
        .set_value(
            PropertyIndex(PROP_TIMELINE_DURATION),
            Value::Struct(uno_props::StructValue::Duration(uno_types::Duration::TimeSpan(0))),
        )
        .expect("Duration");
    uno_anim::Storyboard::set_target_name(&animation, target_name).expect("TargetName");
    uno_anim::Storyboard::set_target_property(&animation, "Opacity").expect("TargetProperty");
    animation
}

/// The lazy-part template plus a `Sibling` Border and states whose storyboards or setters
/// target the deferred `Part`: `Disabled` animates `Part` first, then `Sibling`; `Faded` animates
/// `Part` again (a second storyboard on the same target); `Tagged` sets `Part.Tag`.
fn lazy_part_states_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    use uno_element::{VisualState, VisualStateGroup, VisualStateManager};
    let panel = lazy_part_template_root(cx);
    let sibling = Border::create();
    cx.register_name("Sibling", &sibling).expect("register Sibling");
    add(&panel, &sibling);

    let storyboard = |animations: &[Strong<DependencyObject>]| {
        let storyboard = uno_anim::Storyboard::create();
        for animation in animations {
            uno_anim::Storyboard::add_child(&storyboard, animation).expect("child");
        }
        storyboard
    };
    let group = VisualStateGroup::create_named("CommonStates");
    let normal = VisualState::create_named("Normal");
    let disabled = VisualState::create_named("Disabled");
    VisualState::set_storyboard(&disabled, Some(&storyboard(&[opacity_to("Part", 0.5), opacity_to("Sibling", 0.25)])))
        .expect("Storyboard");
    let faded = VisualState::create_named("Faded");
    VisualState::set_storyboard(&faded, Some(&storyboard(&[opacity_to("Part", 0.75)]))).expect("Storyboard");
    let tagged = VisualState::create_named("Tagged");
    let setter = uno_styling::Setter::create();
    uno_styling::Setter::set_target(&setter, Some(Value::Str("Part.Tag".into()))).expect("Target");
    uno_styling::Setter::set_value(&setter, Value::Str("set".into())).expect("Value");
    VisualState::add_setter(&tagged, &setter).expect("setter");
    for state in [&normal, &disabled, &faded, &tagged] {
        VisualStateGroup::add_state(&group, state).expect("state");
    }
    VisualStateManager::set_visual_state_groups(&panel, &[group]).expect("groups");
    panel
}

fn control_with_lazy_part_states() -> Strong<DependencyObject> {
    use uno_element::{ContentControl, Control, ControlTemplate};
    use uno_meta::metadata_api::TypeIndex;
    let control = ContentControl::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(uno_meta::tables::TYPE_CONTENTCONTROL),
        TemplateFactory::new(lazy_part_states_root),
    );
    Control::set_template(&control, Some(&template)).expect("Template");
    assert_eq!(Control::apply_template(&control), Ok(true));
    control
}

fn opacity(element: &DependencyObject) -> Value {
    element.get_value(uno_meta::metadata_api::PropertyIndex(uno_meta::tables::PROP_UIELEMENT_OPACITY))
}

/// WinUI realizes a deferred element a VisualState storyboard targets: the `Disabled`
/// storyboard, whose first animation targets the lazy `Part`, realizes it and applies every
/// animation (deferred-items.md 08-03). A second storyboard on the realized part builds nothing.
#[test]
fn storyboard_target_realizes_lazy_element() {
    use uno_element::{Control, VisualStateManager};
    let control = control_with_lazy_part_states();
    let root = Control::template_root(&control).expect("template root");
    assert!(ElementStub::is_element_stub(&raw_child(&root, 0)), "Part starts deferred");
    let before = builds();

    assert!(VisualStateManager::go_to_state(&control, "Disabled", false));
    let part = raw_child(&root, 0);
    assert!(!ElementStub::is_element_stub(&part), "the storyboard realized Part");
    assert_eq!(opacity(&part), Value::F64(0.5), "the Part animation applies");
    assert_eq!(opacity(&raw_child(&root, 1)), Value::F64(0.25), "the Sibling animation applies too");

    assert!(VisualStateManager::go_to_state(&control, "Faded", false));
    assert!(raw_child(&root, 0).ptr_eq(&part), "the same realized element");
    assert_eq!(opacity(&part), Value::F64(0.75));
    assert_eq!(builds() - before, 1, "realized once (T-08-28)");
}

/// WinUI realizes a deferred element a VisualState `Setter.Target` names, then sets the value.
#[test]
fn setter_target_realizes_lazy_element() {
    use uno_element::{Control, VisualStateManager};
    use uno_meta::metadata_api::PropertyIndex;
    use uno_meta::tables::PROP_FRAMEWORKELEMENT_TAG;
    let control = control_with_lazy_part_states();
    let root = Control::template_root(&control).expect("template root");
    assert!(ElementStub::is_element_stub(&raw_child(&root, 0)));

    assert!(VisualStateManager::go_to_state(&control, "Tagged", false));
    let part = raw_child(&root, 0);
    assert!(!ElementStub::is_element_stub(&part), "the setter realized Part");
    assert_eq!(part.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_TAG)), Value::Str("set".into()));
}

// --- Ported: Uno Given_VisualTreeHelper_GetChild stub cases ---------------------------------

/// Uno `AssertWalk`.
fn assert_walk(panel: &DependencyObject, expected: &[&Strong<DependencyObject>]) {
    assert_eq!(VisualTreeHelper::get_children_count(panel), expected.len() as u32);
    for (index, child) in expected.iter().enumerate() {
        let got = VisualTreeHelper::get_child(panel, index as i32).unwrap_or_else(|| panic!("child {index}"));
        assert!(got.ptr_eq(child), "child {index} is the expected element");
    }
    assert!(VisualTreeHelper::get_child(panel, expected.len() as i32).is_none());
    assert!(VisualTreeHelper::get_child(panel, -1).is_none());
}

/// Ported from Uno `Given_VisualTreeHelper_GetChild.When_StubsSkipped`.
#[test]
fn when_stubs_skipped() {
    let panel = StackPanel::create();
    let a = Border::create();
    let b = Border::create();
    let stub = new_stub();
    add(&panel, &stub);
    add(&panel, &a);
    add(&panel, &new_stub());
    add(&panel, &b);
    assert_walk(&panel, &[&a, &b]);

    let children = Panel::children(&panel).expect("children");
    assert!(UIElementCollection::remove(&children, &Value::Object(stub)));
    assert_walk(&panel, &[&a, &b]);
}

/// Ported from Uno `Given_VisualTreeHelper_GetChild.When_StubMaterialized`.
#[test]
fn when_stub_materialized() {
    let panel = StackPanel::create();
    let a = Border::create();
    let stub = new_stub();
    add(&panel, &a);
    add(&panel, &stub);
    assert_walk(&panel, &[&a]);

    ElementStub::set_load(&stub, true);
    assert_eq!(VisualTreeHelper::get_children_count(&panel), 2);
    assert!(VisualTreeHelper::get_child(&panel, 0).expect("a").ptr_eq(&a));
    let second = VisualTreeHelper::get_child(&panel, 1).expect("materialized child");
    assert!(!ElementStub::is_element_stub(&second));
}

/// Ported from Uno `Given_VisualTreeHelper_GetChild.When_StubsCleared_ThenFastPath`.
#[test]
fn when_stubs_cleared_then_fast_path() {
    let panel = StackPanel::create();
    add(&panel, &new_stub());
    UIElementCollection::clear(&Panel::children(&panel).expect("children")).expect("clear");
    let a = Border::create();
    add(&panel, &a);
    assert_walk(&panel, &[&a]);
}

// --- Ported: Uno Given_VisualTreeHelper x:Load row --------------------------------------------

/// Ported from Uno `Given_VisualTreeHelper.When_ElementStub_Not_Counted`: the `xLoad_Visibility`
/// page (`<Border x:Name="LazyLoadedBorder" x:Load="False" Visibility="Visible">` as the Page's
/// content), code-built (Phase 3 D-11), shown as the window content: the unmaterialized stub is
/// not a visual child of the page.
#[test]
fn when_element_stub_not_counted() {
    use uno_element::{Page, UserControl};
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 400.0 }, 1.0);
    let page = Page::create();
    let stub = new_stub();
    UserControl::set_content(&page, Value::Object(stub.clone())).expect("Content");

    root.set_content(&page);
    root.layout().expect("layout");
    root.pump();

    assert!(!ElementStub::is_materialized(&stub), "x:Load=\"False\" stays unloaded");
    assert_eq!(VisualTreeHelper::get_children_count(&page), 0);
    assert!(VisualTreeHelper::get_child(&page, 0).is_none());
}
