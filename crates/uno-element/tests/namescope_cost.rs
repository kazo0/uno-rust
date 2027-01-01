//! What the name registry costs, and what it does with entries whose owner is dead. The registry
//! removes dead entries rarely, so each function has to look whether the entry it found is alive.
//! The tests count work and read no clock. The counters exist only with `debug_assertions`.

// Without the counters a part of this file has no user.
#![cfg_attr(not(debug_assertions), allow(dead_code, unused_imports))]

mod support;

use std::cell::RefCell;

use uno_base::Strong;
use uno_element::{
    Border, Button, Canvas, ContentControl, Control, ControlTemplate, FrameworkElement, Grid, StackPanel,
    TemplateContext, TemplateFactory, TemplateNamescope, UserControl, register_name, remove_name_scope,
    unregister_name,
};
use uno_meta::metadata_api::TypeIndex;
use uno_meta::tables::{TYPE_BUTTON, TYPE_USERCONTROL};
use uno_props::namescope::{find_template_name, name_of, template_scope_elements, templated_parent};
use uno_props::{ClassVTable, DependencyObject};
#[cfg(debug_assertions)]
use {
    uno_props::namescope::{peek_entry_count, peek_visited_entries},
    uno_element::{Panel, UIElementCollection},
    uno_props::Value,
    uno_types::SizeF,
};

const PARTS: [&str; 4] = ["PART_Root", "PART_Grid", "PART_Left", "PART_Right"];

/// `<Border x:Name="PART_Root"><Grid x:Name="PART_Grid">` with two named borders.
fn template_root(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let (root, grid, left, right) = (Border::create(), Grid::create(), Border::create(), Border::create());
    support::append_child(&grid, &left);
    support::append_child(&grid, &right);
    Border::set_child(&root, Some(&grid)).expect("child");
    for (name, part) in PARTS.iter().zip([&root, &grid, &left, &right]) {
        cx.register_name(name, part).expect("register the part");
    }
    root
}

/// The entries that sweeps and lookups visit while `count` templated Buttons are made, laid out
/// in a live tree and asked for their parts.
#[cfg(debug_assertions)]
fn work_of(count: usize) -> u64 {
    // Each run starts with an empty registry and its first limit.
    assert_eq!(uno_element::scope_count(), 0, "no run leaves a table behind");
    let before = peek_visited_entries();
    let root = support::TestRoot::new(SizeF { width: 400.0, height: 400.0 }, 1.0);
    let panel = StackPanel::create();
    root.set_content(&panel);
    let template = ControlTemplate::create_for_target(TypeIndex(TYPE_BUTTON), TemplateFactory::new(template_root));
    for _ in 0..count {
        let button = Button::create();
        Control::set_template(&button, Some(&template)).expect("Template");
        support::append_child(&panel, &button);
    }
    root.layout().expect("layout");
    let children = Panel::children(&panel).expect("children");
    for index in 0..count {
        let Ok(Value::Object(button)) = UIElementCollection::get_at(&children, index as u32) else { panic!("no button {index}") };
        let part = Control::template_root(&button).expect("the template is applied");
        for name in PARTS {
            assert!(FrameworkElement::find_name(&part, name).is_some(), "{name} of button {index}");
        }
    }
    peek_visited_entries() - before
}

#[cfg(debug_assertions)]
#[test]
fn four_times_the_controls_cost_about_four_times_the_work() {
    let small = work_of(100);
    let large = work_of(400);
    println!("visited entries: {small} for 100 controls, {large} for 400 controls");
    assert!(small > 0, "the counter counts");
    assert!(large <= 8 * small, "400 controls visit {large} entries, 100 controls visit {small}");
}

#[cfg(debug_assertions)]
#[test]
fn many_scopes_that_come_and_go_stay_few() {
    for index in 0..5_000 {
        let control = ContentControl::create();
        let part = Canvas::create();
        register_name(&control, "part", &part).expect("standard name");
        TemplateNamescope::new(&control).register_name("PART", &part).expect("template name");
        let entries = peek_entry_count();
        assert!(entries <= 128, "{entries} entries after {index} controls, one of them alive");
    }
}

/// Nothing sweeps here: both entries are still in the registry when it is asked.
#[test]
fn a_scope_of_a_dead_owner_is_not_found() {
    // The owner dies and the named elements live on.
    let owner = UserControl::create();
    let (named, part) = (Canvas::create(), Canvas::create());
    named.set_parent(Some(&owner));
    register_name(&owner, "named", &named).expect("standard name");
    TemplateNamescope::new(&owner).register_name("PART", &part).expect("template name");
    assert_eq!(name_of(&named).as_deref(), Some("named"));
    assert_eq!(name_of(&part).as_deref(), Some("PART"));
    assert!(templated_parent(&part).is_some_and(|parent| parent.ptr_eq(&owner)));
    drop(owner);
    assert_eq!(name_of(&named), None);
    assert_eq!(name_of(&part), None);
    assert!(FrameworkElement::find_name(&named, "named").is_none());
    assert!(FrameworkElement::find_name(&part, "PART").is_none());
    assert!(templated_parent(&part).is_none());

    // The member dies and its templated parent lives on.
    let parent = ContentControl::create();
    let member = Canvas::create();
    TemplateNamescope::new(&parent).register_name("PART", &member).expect("template name");
    drop(member);
    assert!(find_template_name(&parent, "PART").is_none());
    assert!(template_scope_elements(&parent).is_empty());

    // Two tables and one link of the dead owner; one table and one link of the living one.
    #[cfg(debug_assertions)]
    assert_eq!(peek_entry_count(), 5, "a sweep removed what this test looks at");
}

thread_local! {
    /// The child that outlives its owner, and every answer that was not "nothing".
    static CHILD: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
    static FOUND: RefCell<Option<Vec<&'static str>>> = const { RefCell::new(None) };
}

/// Runs in the release of the owner: it has no strong reference any more, its entries are still
/// in the registry. The class gives the hook the owner itself.
fn ask_while_dying(owner: &DependencyObject, _out: &mut Vec<Strong<DependencyObject>>) {
    let child = CHILD.with_borrow(Clone::clone).expect("the child");
    let answers = [
        ("find_name from the child", FrameworkElement::find_name(&child, "child").is_some()),
        ("templated parent of the child", templated_parent(&child).is_some()),
        ("name of the child", name_of(&child).is_some()),
        ("find_name from the owner", FrameworkElement::find_name(owner, "child").is_some()),
        ("template name of the owner", find_template_name(owner, "PART").is_some()),
        ("template elements of the owner", !template_scope_elements(owner).is_empty()),
        ("templated parent of the owner", templated_parent(owner).is_some()),
        ("a name to remove", unregister_name(owner, "child")),
        ("a table to remove", remove_name_scope(owner)),
    ];
    FOUND.set(Some(answers.into_iter().filter(|(_, found)| *found).map(|(what, _)| what).collect()));
}

static DYING: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_USERCONTROL),
    base: Some(UserControl::class_vtable()),
    drain_class_data: Some(ask_while_dying),
    ..ClassVTable::EMPTY
};

#[test]
fn a_lookup_while_the_owner_is_destroyed_finds_nothing() {
    let outer = ContentControl::create();
    let owner = DependencyObject::new(&DYING);
    let child = Canvas::create();
    child.set_parent(Some(&owner));
    register_name(&owner, "child", &child).expect("standard name");
    TemplateNamescope::new(&owner).register_name("PART", &child).expect("template name");
    TemplateNamescope::new(&outer).register_name("PART_Owner", &owner).expect("member of the outer template");
    assert!(templated_parent(&owner).is_some() && FrameworkElement::find_name(&owner, "child").is_some());

    CHILD.set(Some(child));
    drop(owner);
    assert_eq!(FOUND.take().expect("the hook ran"), Vec::<&str>::new(), "found in a registry of the dead");
}

#[test]
fn a_new_object_at_an_old_address_has_no_names() {
    let parent = ContentControl::create();
    for index in 0..2_000 {
        let object = ContentControl::create();
        assert!(FrameworkElement::find_name(&object, "old").is_none(), "object {index} has a standard scope");
        assert!(find_template_name(&object, "OLD").is_none(), "object {index} has a template scope");
        assert!(templated_parent(&object).is_none(), "object {index} has a templated parent");
        assert_eq!(name_of(&object), None, "object {index} has a name");
        register_name(&object, "old", &object).expect("standard name");
        TemplateNamescope::new(&object).register_name("OLD", &object).expect("template name");
        uno_props::namescope::set_templated_parent(&object, &parent);
    }
}
