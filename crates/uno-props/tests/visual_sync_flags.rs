//! The dirty flags of the visual sync: what a property change, a parent change and a theme
//! change mark, and that the ancestor path always leads to a marked object.

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_CANVAS_ZINDEX, PROP_CONTROL_FONTSIZE, PROP_FRAMEWORKELEMENT_FLOWDIRECTION,
    PROP_UIELEMENT_OPACITY, TYPE_CONTROL, TYPE_GRID, TYPE_SOLIDCOLORBRUSH, TYPE_TRANSLATETRANSFORM,
};
use uno_props::visual_sync::{
    FORCE, RECORD, RENDER, RENDER_PATH, SELF, SYNC, SYNC_PATH, mark_render, mark_render_path,
    mark_self, peek, take,
};
use uno_props::{BaseSource, ClassVTable, DependencyObject, Value};

const OPACITY: PropertyIndex = PropertyIndex(PROP_UIELEMENT_OPACITY);
const FLOW_DIRECTION: PropertyIndex = PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION);

/// The children of an [`element`], for the inherited-property propagation.
struct Children(Vec<Strong<DependencyObject>>);

static ELEMENT: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_GRID),
    for_each_child: Some(|object, f| {
        let children = object
            .class_data::<Children, _>(|c| c.0.clone())
            .unwrap_or_default();
        children.iter().for_each(f);
    }),
    // Does not chain: the marks must not depend on the class hooks.
    on_property_changed: Some(|_, _| {}),
    ..ClassVTable::EMPTY
};

fn element() -> Strong<DependencyObject> {
    let element = DependencyObject::new(&ELEMENT);
    element.set_class_data(Children(Vec::new()));
    element
}

fn add(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    parent.class_data_mut::<Children, _>(|c| c.0.push(child.clone()));
    child.set_parent(Some(parent));
}

/// root -> middle -> leaf, all clean.
fn clean_chain() -> [Strong<DependencyObject>; 3] {
    let chain = [element(), element(), element()];
    add(&chain[0], &chain[1]);
    add(&chain[1], &chain[2]);
    clean(&chain);
    chain
}

fn clean(objects: &[Strong<DependencyObject>]) {
    for object in objects {
        take(object, SYNC | RECORD);
    }
}

fn flags<const N: usize>(objects: &[Strong<DependencyObject>; N]) -> [u8; N] {
    std::array::from_fn(|i| peek(&objects[i]))
}

#[test]
fn a_new_object_is_dirty_for_both_walks() {
    assert_eq!(peek(&element()), SELF | FORCE | SYNC_PATH | RENDER | RENDER_PATH);
}

#[test]
fn a_property_change_marks_the_object_and_the_path_to_its_root() {
    let chain = clean_chain();
    chain[2].set_value(OPACITY, Value::F64(0.5)).unwrap();
    assert_eq!(flags(&chain), [SYNC_PATH, SYNC_PATH, SELF]);
}

#[test]
fn marking_stops_at_the_first_ancestor_on_the_path() {
    let chain = clean_chain();
    mark_self(&chain[2]);
    // Not a state a walk leaves behind; it shows where the second climb ends.
    take(&chain[0], SYNC);
    mark_self(&chain[2]);
    assert_eq!(flags(&chain), [0, SYNC_PATH, SELF]);
}

#[test]
fn a_flag_left_on_the_object_itself_does_not_stop_the_climb() {
    let chain = clean_chain();
    mark_self(&chain[2]);
    clean(&chain[..2]);
    mark_self(&chain[2]);
    assert_eq!(flags(&chain), [SYNC_PATH, SYNC_PATH, SELF]);
}

#[test]
fn attaching_a_marked_detached_subtree_marks_the_new_ancestors() {
    let chain = clean_chain();
    let detached = element();
    mark_self(&detached);
    mark_render(&detached);
    add(&chain[2], &detached);
    assert_eq!(
        flags(&chain),
        [
            SYNC_PATH | RENDER_PATH,
            SYNC_PATH | RENDER_PATH,
            SELF | SYNC_PATH | RENDER_PATH
        ]
    );
}

#[test]
fn reparenting_marks_the_child_and_both_parents() {
    let old = clean_chain();
    let new = clean_chain();
    old[2].set_parent(Some(&new[1]));
    assert_eq!(peek(&old[2]), SELF | FORCE);
    assert_eq!(flags(&[old[0].clone(), old[1].clone()]), [SYNC_PATH, SELF]);
    assert_eq!(
        flags(&[new[0].clone(), new[1].clone()]),
        [SYNC_PATH | RENDER_PATH, SELF | SYNC_PATH | RENDER_PATH]
    );

    clean(&old);
    clean(&new);
    old[2].set_parent(Some(&new[1]));
    assert_eq!(flags(&new), [0; 3], "the same parent again changes nothing");
}

#[test]
fn parenting_a_transform_or_a_brush_marks_no_element() {
    static OTHER: ClassVTable = ClassVTable::EMPTY;
    for ty in [TYPE_TRANSLATETRANSFORM, TYPE_SOLIDCOLORBRUSH] {
        let chain = clean_chain();
        let object = DependencyObject::with_type(TypeIndex(ty), &OTHER);
        object.set_parent(Some(&chain[2]));
        assert_eq!(flags(&chain), [0; 3]);
    }
}

#[test]
fn every_value_source_marks_when_the_effective_value_changes() {
    type Write = fn(&DependencyObject);
    let writes: [(&str, Write); 6] = [
        ("style", |o| {
            o.set_value_with_source(OPACITY, Value::F64(0.9), BaseSource::Style).unwrap()
        }),
        ("local", |o| o.set_value(OPACITY, Value::F64(0.8)).unwrap()),
        ("animated", |o| o.set_animated_value(OPACITY, Value::F64(0.7)).unwrap()),
        ("clear animated", |o| o.clear_animated_value(OPACITY).unwrap()),
        ("clear local", |o| o.clear_value(OPACITY).unwrap()),
        ("coerced", |o| {
            o.set_coerced_value(OPACITY, Some(Value::F64(0.1))).unwrap();
        }),
    ];
    let chain = clean_chain();
    for (name, write) in writes {
        write(&chain[2]);
        assert_eq!(flags(&chain), [SYNC_PATH, SYNC_PATH, SELF], "{name}");
        clean(&chain);
    }
}

#[test]
fn a_write_that_keeps_the_effective_value_marks_nothing() {
    let chain = clean_chain();
    chain[2].set_value(OPACITY, Value::F64(1.0)).unwrap();
    assert_eq!(flags(&chain), [0; 3], "the default again");
    chain[2].set_value(OPACITY, Value::F64(0.5)).unwrap();
    clean(&chain);
    chain[2]
        .set_value_with_source(OPACITY, Value::F64(0.2), BaseSource::Style)
        .unwrap();
    assert_eq!(flags(&chain), [0; 3], "a style value under the local value");
}

#[test]
fn an_inherited_change_forces_every_subtree_it_reaches() {
    let chain = clean_chain();
    let local = element();
    local.set_value(FLOW_DIRECTION, Value::Enum(0)).unwrap();
    add(&chain[0], &local);
    clean(&chain);
    clean(std::slice::from_ref(&local));

    chain[0].set_value(FLOW_DIRECTION, Value::Enum(1)).unwrap();
    for object in &chain {
        assert_ne!(peek(object) & FORCE, 0);
    }
    // The child with its own value is reached through its parent's flag only.
    assert_eq!(peek(&local), 0);

    let control = DependencyObject::with_type(TypeIndex(TYPE_CONTROL), &ELEMENT);
    take(&control, SYNC);
    control
        .set_value(PropertyIndex(PROP_CONTROL_FONTSIZE), Value::F64(20.0))
        .unwrap();
    assert_ne!(peek(&control) & FORCE, 0, "a text formatting property");
}

#[test]
fn a_z_index_change_marks_the_parent_too() {
    let chain = clean_chain();
    chain[2].set_value(PropertyIndex(PROP_CANVAS_ZINDEX), Value::I32(3)).unwrap();
    assert_eq!(flags(&chain), [SYNC_PATH, SELF | SYNC_PATH, SELF]);
}

#[test]
fn theme_and_frozen_foreground_changes_mark() {
    let chain = clean_chain();
    uno_props::notify_theme_changed(&chain[0], uno_props::Theme::Dark);
    for object in &chain {
        assert_ne!(peek(object) & SELF, 0);
    }
    clean(&chain);
    uno_props::text_formatting::freeze_foreground(&chain[1], Value::Bool(true));
    assert_ne!(peek(&chain[1]) & FORCE, 0);
    clean(&chain);
    uno_props::text_formatting::unfreeze_foreground(&chain[1]);
    assert_ne!(peek(&chain[1]) & FORCE, 0);
}

#[test]
fn the_render_path_is_separate_from_the_sync_path() {
    let chain = clean_chain();
    mark_render(&chain[2]);
    assert_eq!(flags(&chain), [RENDER_PATH, RENDER_PATH, RENDER]);
    clean(&chain);
    mark_render_path(&chain[1]);
    assert_eq!(flags(&chain), [RENDER_PATH, RENDER_PATH, 0]);
}
