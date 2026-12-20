//! Property inheritance along the element tree (OBJM-05): the same-DP lazy walk, the
//! cross-DP text-formatting family, and the RequestedTheme theme walk.
//!
//! Port of:
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/PropertySystem.cpp
//!   winui@14364e6c src/dxaml/xcp/core/text/common/InheritedProperties.cpp
//!   winui@14364e6c src/dxaml/xcp/core/text/common/TextFormatting.cpp
//!   winui@14364e6c src/dxaml/xcp/components/DependencyObject/Theming.cpp
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.AttachedPropagation.cs
//! Tests: uno@2644c82a6f src/Uno.UI.UnitTests/DependencyProperty/Given_DependencyProperty.DataContext.cs
//!
//! WinUI's three inheritance mechanisms (RESEARCH Pitfall 3) each have their own test group:
//! the same-DP walk (`GetValueInherited`, PropertySystem.cpp:858), the text-formatting family
//! (`GetCorrespondingInheritedProperty`, InheritedProperties.cpp:502), and the theme walk
//! (`NotifyThemeChanged`, Theming.cpp:110).

use std::cell::RefCell;
use std::ffi::c_void;
use std::ptr;

use uno_base::Strong;
use uno_dispatch::DispatcherQueue;
use uno_element::{
    Canvas, ContentRoot, Panel, TextBlock, UIElementCollection, UserControl,
};
use uno_host::HostCallbacks;
use uno_meta::dynamic_metadata::{register_property, register_type};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::{
    BaseSource, DependencyObject, PropertyChange, SolidColorBrush, Theme, Value,
    effective_theme, register_theme_changed_listener, unregister_theme_changed_listener,
};

thread_local! {
    static LEAF_CHANGES: RefCell<Vec<(Value, Value)>> = const { RefCell::new(Vec::new()) };
    static THEME_LOG: RefCell<Vec<(usize, Theme, Theme)>> = const { RefCell::new(Vec::new()) };
    static REENTER_ROOT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

extern "C" fn noop(_: *mut c_void) {}

fn queue() -> DispatcherQueue {
    DispatcherQueue::create_on_current_thread(HostCallbacks {
        ctx: ptr::null_mut(),
        wake: noop,
        request_frame: noop,
    })
}

fn take_theme_log() -> Vec<(usize, Theme, Theme)> {
    THEME_LOG.with(|log| log.borrow_mut().drain(..).collect())
}

fn record_theme_change(
    _ctx: *mut c_void,
    sender: &DependencyObject,
    old_theme: Theme,
    new_theme: Theme,
) {
    let address = sender as *const DependencyObject as usize;
    THEME_LOG.with(|log| log.borrow_mut().push((address, old_theme, new_theme)));
}

extern "C" fn record_leaf_change(
    _ctx: *mut c_void,
    _sender: *const DependencyObject,
    change: *const PropertyChange,
) {
    let change = unsafe { &*change };
    LEAF_CHANGES.with(|log| {
        log.borrow_mut()
            .push((change.old_value.clone(), change.new_value.clone()))
    });
}

fn take_leaf_changes() -> Vec<(Value, Value)> {
    LEAF_CHANGES.with(|log| log.borrow_mut().drain(..).collect())
}

fn append(parent: &Strong<DependencyObject>, child: Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    UIElementCollection::append(&children, Value::Object(child)).expect("append child");
}

fn text(value: &str) -> Value {
    Value::Str(value.into())
}

// --- Task 1 tracer: DataContext inherited down the tree and change propagation -----------

#[test]
fn tracer_data_context_set_on_root_is_effective_on_grandchild_and_notifies() {
    let _ = take_leaf_changes();
    let root = Canvas::create();
    let middle = Canvas::create();
    let leaf = Canvas::create();
    append(&root, middle.clone());
    append(&middle, leaf.clone());

    let data_context = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);
    leaf.register_property_changed_callback(data_context, record_leaf_change, ptr::null_mut());
    assert_eq!(leaf.get_value(data_context), Value::Null);

    // Root value: the grandchild reads it and its observer fires once.
    root.set_value(data_context, text("root")).unwrap();
    assert_eq!(leaf.get_value(data_context), text("root"));
    assert_eq!(take_leaf_changes(), vec![(Value::Null, text("root"))]);

    // A local value on the middle shadows the root for the grandchild.
    middle.set_value(data_context, text("middle")).unwrap();
    assert_eq!(leaf.get_value(data_context), text("middle"));
    assert_eq!(take_leaf_changes(), vec![(text("root"), text("middle"))]);

    // Clearing the middle's local value falls back to the root's.
    middle.clear_value(data_context).unwrap();
    assert_eq!(leaf.get_value(data_context), text("root"));
    assert_eq!(take_leaf_changes(), vec![(text("middle"), text("root"))]);
}

// --- Task 2: FlowDirection, the text formatting family, SC-1 matrix ---------------------

#[test]
fn flow_direction_inherited_and_local_shadows() {
    let root = Canvas::create();
    let leaf = Canvas::create();
    append(&root, leaf.clone());
    let flow = PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION);
    let right_to_left = Value::Enum(1);
    let left_to_right = Value::Enum(0);

    assert_eq!(leaf.get_value(flow), left_to_right);
    root.set_value(flow, right_to_left.clone()).unwrap();
    assert_eq!(leaf.get_value(flow), right_to_left);
    assert_eq!(leaf.base_value_source(flow), BaseSource::Inherited);

    let _ = take_leaf_changes();
    leaf.register_property_changed_callback(flow, record_leaf_change, ptr::null_mut());
    leaf.set_value(flow, left_to_right.clone()).unwrap();
    assert_eq!(leaf.get_value(flow), left_to_right);
    assert_eq!(take_leaf_changes(), vec![(right_to_left.clone(), left_to_right.clone())]);

    // A local value on the leaf shadows the root; changing the root notifies nothing.
    root.set_value(flow, left_to_right.clone()).unwrap();
    assert_eq!(leaf.get_value(flow), left_to_right);
    assert!(take_leaf_changes().is_empty(), "shadowed leaf is not notified");
}

#[test]
fn font_size_cross_dp_inherits_from_control_to_textblock() {
    let host = UserControl::create();
    let text_block = TextBlock::create();
    UserControl::set_content(&host, Value::Object(text_block.clone())).unwrap();
    let control_size = PropertyIndex(PROP_CONTROL_FONTSIZE);
    let block_size = PropertyIndex(PROP_TEXTBLOCK_FONTSIZE);

    host.set_value(control_size, Value::F64(20.0)).unwrap();
    assert_eq!(
        text_block.get_value(block_size),
        Value::F64(20.0),
        "Control.FontSize 20 is the TextBlock's effective FontSize"
    );

    // A local TextBlock.FontSize shadows the Control's family value.
    text_block.set_value(block_size, Value::F64(12.0)).unwrap();
    assert_eq!(text_block.get_value(block_size), Value::F64(12.0));

    let _ = take_leaf_changes();
    text_block.register_property_changed_callback(block_size, record_leaf_change, ptr::null_mut());
    text_block.clear_value(block_size).unwrap();
    assert_eq!(text_block.get_value(block_size), Value::F64(20.0));
    assert_eq!(
        take_leaf_changes(),
        vec![(Value::F64(12.0), Value::F64(20.0))]
    );

    // Changing the ancestor notifies the descendant on its own FontSize DP.
    host.set_value(control_size, Value::F64(16.0)).unwrap();
    assert_eq!(text_block.get_value(block_size), Value::F64(16.0));
    assert_eq!(
        take_leaf_changes(),
        vec![(Value::F64(20.0), Value::F64(16.0))]
    );
}

#[test]
fn is_text_scale_factor_enabled_cross_dp_inherits_from_control_to_textblock() {
    let host = UserControl::create();
    let text_block = TextBlock::create();
    let control_scale = PropertyIndex(PROP_CONTROL_ISTEXTSCALEFACTORENABLED);
    let block_scale = PropertyIndex(PROP_TEXTBLOCK_ISTEXTSCALEFACTORENABLED);

    assert_eq!(
        text_block.get_value(block_scale),
        Value::Bool(true),
        "an unparented TextBlock reads the default true"
    );

    UserControl::set_content(&host, Value::Object(text_block.clone())).unwrap();
    host.set_value(control_scale, Value::Bool(false)).unwrap();
    assert_eq!(
        text_block.get_value(block_scale),
        Value::Bool(false),
        "Control.IsTextScaleFactorEnabled false reaches the TextBlock"
    );

    // A local TextBlock value shadows the Control's family value.
    text_block.set_value(block_scale, Value::Bool(true)).unwrap();
    assert_eq!(text_block.get_value(block_scale), Value::Bool(true));

    let _ = take_leaf_changes();
    text_block.register_property_changed_callback(block_scale, record_leaf_change, ptr::null_mut());
    text_block.clear_value(block_scale).unwrap();
    assert_eq!(text_block.get_value(block_scale), Value::Bool(false));
    assert_eq!(
        take_leaf_changes(),
        vec![(Value::Bool(true), Value::Bool(false))]
    );

    // Changing the ancestor notifies the descendant on its own IsTextScaleFactorEnabled DP.
    host.set_value(control_scale, Value::Bool(true)).unwrap();
    assert_eq!(text_block.get_value(block_scale), Value::Bool(true));
    assert_eq!(
        take_leaf_changes(),
        vec![(Value::Bool(false), Value::Bool(true))]
    );
}

#[test]
fn foreground_inherits_across_control_and_textblock() {
    let host = UserControl::create();
    let panel = Canvas::create();
    let text_block = TextBlock::create();
    append(&panel, text_block.clone());
    UserControl::set_content(&host, Value::Object(panel)).unwrap();

    let host_brush = SolidColorBrush::create();
    let local_brush = SolidColorBrush::create();
    let control_foreground = PropertyIndex(PROP_CONTROL_FOREGROUND);
    let block_foreground = PropertyIndex(PROP_TEXTBLOCK_FOREGROUND);
    // With no ancestor value, the framework default text brush (generic.xaml
    // `DefaultTextForegroundThemeBrush`, `GetDefaultInheritedPropertyValue`).
    let Value::Object(default_brush) = text_block.get_value(block_foreground) else {
        panic!("the default text brush");
    };
    assert!(!default_brush.ptr_eq(&host_brush));

    host.set_value(control_foreground, Value::Object(host_brush.clone()))
        .unwrap();
    assert_eq!(
        text_block.get_value(block_foreground),
        Value::Object(host_brush.clone()),
        "Foreground follows the text formatting family"
    );

    text_block
        .set_value(block_foreground, Value::Object(local_brush.clone()))
        .unwrap();
    assert_eq!(text_block.get_value(block_foreground), Value::Object(local_brush));

    text_block.clear_value(block_foreground).unwrap();
    assert_eq!(text_block.get_value(block_foreground), Value::Object(host_brush));
}

#[test]
fn matrix_inherited_property_precedence_and_callbacks() {
    let _ = take_leaf_changes();
    let root = Canvas::create();
    let leaf = Canvas::create();
    append(&root, leaf.clone());
    let data_context = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);
    leaf.register_property_changed_callback(data_context, record_leaf_change, ptr::null_mut());

    assert_eq!(leaf.get_value(data_context), Value::Null);
    assert_eq!(leaf.base_value_source(data_context), BaseSource::Default);

    // default -> inherited (ancestor set)
    root.set_value(data_context, text("a")).unwrap();
    assert_eq!(leaf.get_value(data_context), text("a"));
    assert_eq!(leaf.base_value_source(data_context), BaseSource::Inherited);

    // -> style
    leaf.set_value_with_source(data_context, text("b"), BaseSource::Style)
        .unwrap();
    assert_eq!(leaf.get_value(data_context), text("b"));
    assert_eq!(leaf.base_value_source(data_context), BaseSource::Style);

    // -> local
    leaf.set_value(data_context, text("c")).unwrap();
    assert_eq!(leaf.get_value(data_context), text("c"));
    assert_eq!(leaf.base_value_source(data_context), BaseSource::Local);

    // -> animated
    leaf.set_animated_value(data_context, text("d")).unwrap();
    assert_eq!(leaf.get_value(data_context), text("d"));
    assert!(leaf.is_animated(data_context));

    // clear in reverse: animation, local, style, inherited
    leaf.clear_animated_value(data_context).unwrap();
    assert_eq!(leaf.get_value(data_context), text("c"));
    assert_eq!(leaf.base_value_source(data_context), BaseSource::Local);

    leaf.clear_value(data_context).unwrap();
    assert_eq!(leaf.get_value(data_context), text("b"));
    assert_eq!(leaf.base_value_source(data_context), BaseSource::Style);

    leaf.clear_value_with_source(data_context, BaseSource::Style)
        .unwrap();
    assert_eq!(leaf.get_value(data_context), text("a"));
    assert_eq!(leaf.base_value_source(data_context), BaseSource::Inherited);

    root.clear_value(data_context).unwrap();
    assert_eq!(leaf.get_value(data_context), Value::Null);
    assert_eq!(leaf.base_value_source(data_context), BaseSource::Default);

    assert_eq!(
        take_leaf_changes(),
        vec![
            (Value::Null, text("a")),
            (text("a"), text("b")),
            (text("b"), text("c")),
            (text("c"), text("d")),
            (text("d"), text("c")),
            (text("c"), text("b")),
            (text("b"), text("a")),
            (text("a"), Value::Null),
        ]
    );
}

// --- Ported Given_DependencyProperty.AttachedPropagation.cs -----------------------------

/// Registers the Uno test's `MyAttachedPropType.MyProperty`: an attached, inheriting int
/// property defaulting to 0.
fn my_attached_property() -> PropertyIndex {
    let owner =
        register_type("Uno.Element.Tests.MyAttachedPropType", TypeIndex(TYPE_DEPENDENCYOBJECT))
            .unwrap();
    register_property(
        owner,
        "MyProperty",
        VALUE_KIND_I32,
        0,
        PROP_FLAG_ATTACHED | PROP_FLAG_INHERITS,
    )
    .unwrap()
}

#[test]
fn when_simple_inheritance_late() {
    let property = my_attached_property();
    let root = Canvas::create();
    let child = Canvas::create();
    append(&root, child.clone());

    root.set_value(property, Value::I32(42)).unwrap();
    assert_eq!(child.get_value(property), Value::I32(42));

    root.set_value(property, Value::I32(43)).unwrap();
    assert_eq!(child.get_value(property), Value::I32(43));
}

#[test]
fn when_simple_inheritance_early() {
    let property = my_attached_property();
    let root = Canvas::create();
    let child = Canvas::create();
    assert_eq!(child.get_value(property), Value::I32(0));

    append(&root, child.clone());
    root.set_value(property, Value::I32(42)).unwrap();
    assert_eq!(child.get_value(property), Value::I32(42));
}

#[test]
fn when_simple_inheritance_late_event() {
    let property = my_attached_property();
    let root = Canvas::create();
    let child = Canvas::create();
    append(&root, child.clone());

    let _ = take_leaf_changes();
    child.register_property_changed_callback(property, record_leaf_change, ptr::null_mut());
    root.set_value(property, Value::I32(42)).unwrap();
    assert_eq!(child.get_value(property), Value::I32(42));
    assert_eq!(
        take_leaf_changes(),
        vec![(Value::I32(0), Value::I32(42))]
    );
}

#[test]
fn when_simple_inheritance_early_event() {
    let property = my_attached_property();
    let root = Canvas::create();
    let child = Canvas::create();

    let _ = take_leaf_changes();
    child.register_property_changed_callback(property, record_leaf_change, ptr::null_mut());
    root.set_value(property, Value::I32(42)).unwrap();
    assert!(take_leaf_changes().is_empty(), "child is not attached yet");

    append(&root, child.clone());
    assert_eq!(child.get_value(property), Value::I32(42));
    assert_eq!(
        take_leaf_changes(),
        vec![(Value::I32(0), Value::I32(42))]
    );
}

// --- Ported Given_DependencyProperty.DataContext.cs -------------------------------------

#[test]
fn when_data_context_inherited_and_parent_changed() {
    let sut = Canvas::create();
    let parent1 = Canvas::create();
    let parent2 = Canvas::create();
    let data_context = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);
    parent1.set_value(data_context, Value::I32(10)).unwrap();
    parent2.set_value(data_context, Value::I32(42)).unwrap();

    sut.set_parent(Some(&parent1));
    assert_eq!(sut.get_value(data_context), Value::I32(10));
    sut.set_parent(Some(&parent2));
    assert_eq!(sut.get_value(data_context), Value::I32(42));
}

#[test]
fn when_data_context_inherited_and_child_removed() {
    let sut = Canvas::create();
    let independent_child = Canvas::create();
    let parent = Canvas::create();
    append(&parent, independent_child.clone());
    append(&parent, sut.clone());
    let data_context = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);
    parent.set_value(data_context, Value::I32(42)).unwrap();
    assert_eq!(sut.get_value(data_context), Value::I32(42));

    let _ = take_leaf_changes();
    parent.register_property_changed_callback(data_context, record_leaf_change, ptr::null_mut());
    independent_child
        .register_property_changed_callback(data_context, record_leaf_change, ptr::null_mut());
    sut.register_property_changed_callback(data_context, record_leaf_change, ptr::null_mut());

    let children = Panel::children(&parent).expect("panel children");
    let index = UIElementCollection::index_of(&children, &Value::Object(sut.clone()));
    UIElementCollection::remove_at(&children, index as u32).unwrap();

    assert_eq!(sut.get_value(data_context), Value::Null);
    // Only the removed child changes: parent's own value and the sibling are untouched.
    assert_eq!(
        take_leaf_changes(),
        vec![(Value::I32(42), Value::Null)]
    );
    assert_eq!(independent_child.get_value(data_context), Value::I32(42));
}

#[test]
fn when_data_context_not_inherited_and_child_removed() {
    // The Uno test links the sibling through a non-inheriting property; in this port the
    // only parent link is the tree, so the sibling is a plain child of the same parent.
    let sut = Canvas::create();
    let independent_child = Canvas::create();
    let parent = Canvas::create();
    append(&parent, independent_child.clone());
    append(&parent, sut.clone());
    let data_context = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);
    parent.set_value(data_context, Value::I32(42)).unwrap();
    assert_eq!(sut.get_value(data_context), Value::I32(42));

    let _ = take_leaf_changes();
    parent.register_property_changed_callback(data_context, record_leaf_change, ptr::null_mut());
    independent_child
        .register_property_changed_callback(data_context, record_leaf_change, ptr::null_mut());
    sut.register_property_changed_callback(data_context, record_leaf_change, ptr::null_mut());

    let children = Panel::children(&parent).expect("panel children");
    let index = UIElementCollection::index_of(&children, &Value::Object(sut.clone()));
    UIElementCollection::remove_at(&children, index as u32).unwrap();

    assert_eq!(sut.get_value(data_context), Value::Null);
    assert_eq!(
        take_leaf_changes(),
        vec![(Value::I32(42), Value::Null)]
    );
    assert_eq!(independent_child.get_value(data_context), Value::I32(42));
}

// --- Task 3: RequestedTheme theme walk and theme on Enter -------------------------------

#[test]
fn theme_requested_theme_is_not_inherited_but_walks_the_subtree() {
    let root = Canvas::create();
    let middle = Canvas::create();
    let leaf = Canvas::create();
    append(&root, middle.clone());
    append(&middle, leaf.clone());
    let requested = PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME);
    assert_eq!(effective_theme(&root), Theme::None);

    root.set_value(requested, Value::Enum(2)).unwrap(); // Dark
    assert_eq!(effective_theme(&root), Theme::Dark);
    assert_eq!(effective_theme(&middle), Theme::Dark);
    assert_eq!(effective_theme(&leaf), Theme::Dark);
    assert_eq!(
        leaf.get_value(requested),
        Value::Enum(0),
        "RequestedTheme is not an inherited DP"
    );

    // A descendant with its own RequestedTheme keeps it for its subtree.
    middle.set_value(requested, Value::Enum(1)).unwrap(); // Light
    assert_eq!(effective_theme(&middle), Theme::Light);
    assert_eq!(effective_theme(&leaf), Theme::Light);
    assert_eq!(effective_theme(&root), Theme::Dark);

    // Clearing falls back to the parent's effective theme.
    middle.clear_value(requested).unwrap();
    assert_eq!(middle.get_value(requested), Value::Enum(0));
    assert_eq!(effective_theme(&middle), Theme::Dark);
    assert_eq!(effective_theme(&leaf), Theme::Dark);
}

#[test]
fn theme_enter_applies_parent_theme_synchronously() {
    let _queue = queue();
    let content_root = ContentRoot::new();
    let root = Canvas::create();
    let requested = PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME);
    root.set_value(requested, Value::Enum(2)).unwrap(); // Dark
    content_root.set_root_visual(Some(root.clone())).unwrap();

    let child = Canvas::create();
    append(&root, child.clone());
    assert_eq!(
        effective_theme(&child),
        Theme::Dark,
        "an element entering a Dark subtree takes the theme during Enter"
    );
}

#[test]
fn theme_change_notifies_listeners_pre_order_once() {
    let _ = take_theme_log();
    let root = Canvas::create();
    let middle = Canvas::create();
    let leaf = Canvas::create();
    append(&root, middle.clone());
    append(&middle, leaf.clone());
    let requested = PropertyIndex(PROP_FRAMEWORKELEMENT_REQUESTEDTHEME);

    let tokens: Vec<u64> = [&root, &middle, &leaf]
        .iter()
        .map(|node| {
            register_theme_changed_listener(node, record_theme_change, ptr::null_mut())
        })
        .collect();
    let address = |node: &Strong<DependencyObject>| {
        &**node as *const DependencyObject as usize
    };

    root.set_value(requested, Value::Enum(2)).unwrap(); // Dark
    assert_eq!(
        take_theme_log(),
        vec![
            (address(&root), Theme::None, Theme::Dark),
            (address(&middle), Theme::None, Theme::Dark),
            (address(&leaf), Theme::None, Theme::Dark),
        ]
    );

    // Setting the same value fires nothing.
    root.set_value(requested, Value::Enum(2)).unwrap();
    assert!(take_theme_log().is_empty());

    root.set_value(requested, Value::Enum(1)).unwrap(); // Light
    assert_eq!(
        take_theme_log(),
        vec![
            (address(&root), Theme::Dark, Theme::Light),
            (address(&middle), Theme::Dark, Theme::Light),
            (address(&leaf), Theme::Dark, Theme::Light),
        ]
    );

    // A removed listener stops firing.
    unregister_theme_changed_listener(&leaf, tokens[2]);
    root.set_value(requested, Value::Enum(2)).unwrap();
    assert_eq!(take_theme_log().len(), 2);
}

// --- Threat-model tests: deep propagation and re-entrant propagation --------------------

#[test]
fn propagation_on_10k_deep_chain_runs_on_a_256_kib_stack() {
    std::thread::Builder::new()
        .stack_size(256 * 1024)
        .spawn(|| {
            let mut top = Canvas::create();
            let leaf = top.clone();
            for _ in 1..10_000 {
                let parent = Canvas::create();
                append(&parent, top);
                top = parent;
            }
            let data_context = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);
            top.set_value(data_context, text("deep")).unwrap();
            assert_eq!(leaf.get_value(data_context), text("deep"));
            top.clear_value(data_context).unwrap();
            assert_eq!(leaf.get_value(data_context), Value::Null);
        })
        .expect("spawn")
        .join()
        .expect("no stack overflow");
}

extern "C" fn reenter_on_first_change(
    _ctx: *mut c_void,
    _sender: *const DependencyObject,
    change: *const PropertyChange,
) {
    let change = unsafe { &*change };
    LEAF_CHANGES.with(|log| {
        log.borrow_mut()
            .push((change.old_value.clone(), change.new_value.clone()))
    });
    if change.new_value == text("a") {
        let root = REENTER_ROOT.with(|cell| cell.borrow().clone());
        if let Some(root) = root {
            root.set_value(
                PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT),
                text("b"),
            )
            .unwrap();
        }
    }
}

#[test]
fn propagation_callback_may_change_an_ancestor_without_a_borrow_panic() {
    let _ = take_leaf_changes();
    let root = Canvas::create();
    let middle = Canvas::create();
    let leaf = Canvas::create();
    append(&root, middle.clone());
    append(&middle, leaf.clone());
    let data_context = PropertyIndex(PROP_FRAMEWORKELEMENT_DATACONTEXT);
    REENTER_ROOT.with(|cell| *cell.borrow_mut() = Some(root.clone()));
    leaf.register_property_changed_callback(data_context, reenter_on_first_change, ptr::null_mut());

    root.set_value(data_context, text("a")).unwrap();

    assert_eq!(leaf.get_value(data_context), text("b"));
    assert_eq!(root.get_value(data_context), text("b"));
    assert_eq!(
        take_leaf_changes(),
        vec![(Value::Null, text("a")), (text("a"), text("b"))]
    );
    REENTER_ROOT.with(|cell| *cell.borrow_mut() = None);
}
