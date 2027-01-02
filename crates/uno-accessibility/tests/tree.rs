mod support;

use std::{cell::Cell, ffi::c_void};
use accesskit::{Action, ActionRequest, NodeId, Role, TreeId};
use support::*;
use uno_accessibility::AccessTree;
use uno_element::automation::{AutomationPeer, FrameworkElementAutomationPeer as Fe};
use uno_element::{Button, EventIndex, FocusState, Panel, RoutedEventArgs, TextBlock, UIElement, UIElementCollection};
use uno_meta::{metadata_api::PropertyIndex, tables::*};
use uno_props::{DependencyObject, Value};

fn click(target_node: NodeId) -> ActionRequest {
    ActionRequest { action: Action::Click, target_node, target_tree: TreeId::ROOT, data: None }
}

#[test]
fn page_order_focus_and_pixels() {
    let text = TextBlock::create();
    TextBlock::set_text(&text, Value::Str("Title".into())).unwrap();
    let a = named(Button::create(), "First");
    let b = named(Button::create(), "Next");
    let disabled = named(Button::create(), "Last");
    disabled.set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false)).unwrap();
    let host = show(&stack(&[&text, &a, &b, &disabled]));
    let mut tree = AccessTree::new();
    let first = build(&mut tree, &host);
    assert_eq!(first.focus, NodeId(1));
    let roles: Vec<_> = first.nodes.iter().map(|(_, n)| n.role()).collect();
    assert_eq!(roles, [Role::Window, Role::Label, Role::Button, Role::Button, Role::Button]);
    let order = ["Title", "First", "Next", "Last"].map(|name| find(&first, name).0);
    assert_eq!(first.nodes[0].1.children(), order);
    let (id, node) = find(&first, "Last");
    assert!(node.is_disabled() && node.supports_action(Action::Click));
    assert!(!tree.perform(host.content_root(), &click(id)));
    let rect = AutomationPeer::get_bounding_rectangle(&Fe::from_element(&b).unwrap()).unwrap();
    assert!(rect.y > 0.0 && rect.width > 0.0);
    let bounds = find(&first, "Next").1.bounds().unwrap();
    assert_eq!(bounds, accesskit::Rect::new(rect.x * 1.5, rect.y * 1.5,
        (rect.x + rect.width) * 1.5, (rect.y + rect.height) * 1.5));
    UIElement::focus(&b, FocusState::Keyboard);
    let next = build(&mut tree, &host);
    assert_eq!(next.focus, order[2]);
    assert_eq!(next.nodes[0].1.children(), order);
    #[cfg(windows)]
    {
        let mut reader = Reader::default();
        reader.take(first);
        reader.take(next);
    }
}

// Uno Given_AccessibleGeometry.cs, visibility on a live panel.
#[test]
fn identity_survives_a_missing_peer_but_never_passes_to_a_replacement() {
    let button = named(Button::create(), "Old");
    let panel = stack(&[&button]);
    let host = show(&panel);
    let mut tree = AccessTree::new();
    let old = find(&build(&mut tree, &host), "Old").0;
    let visibility = PropertyIndex(PROP_UIELEMENT_VISIBILITY);
    button.set_value(visibility, Value::Enum(1)).unwrap();
    assert!(!tree.perform(host.content_root(), &click(old)));
    assert!(Fe::from_element(&button).is_none());
    assert_eq!(build(&mut tree, &host).nodes.len(), 1);
    button.set_value(visibility, Value::Enum(0)).unwrap();
    assert_eq!(find(&build(&mut tree, &host), "Old").0, old);
    let children = Panel::children(&panel).unwrap();
    UIElementCollection::remove_at(&children, 0).unwrap();
    assert!(!tree.perform(host.content_root(), &click(old)));
    drop(button);
    UIElementCollection::append(&children, Value::Object(named(Button::create(), "New"))).unwrap();
    assert!(find(&build(&mut tree, &host), "New").0.0 > old.0);
    assert!(!tree.perform(host.content_root(), &click(old)));
}

#[test]
fn invoke_only_accepts_a_live_button_of_this_tree() {
    thread_local! { static CLICKS: Cell<u32> = const { Cell::new(0) }; }
    extern "C" fn count(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
        CLICKS.set(CLICKS.get() + 1);
    }

    let button = named(Button::create(), "Press");
    UIElement::add_handler(&button, EventIndex(EVENT_BUTTONBASE_CLICK), count, std::ptr::null_mut(), None, false);
    let host = show(&button);
    let mut tree = AccessTree::new();
    let id = find(&build(&mut tree, &host), "Press").0;
    let root = host.content_root();
    assert!(tree.perform(root, &click(id)));
    assert_eq!(CLICKS.get(), 1);
    assert!(!tree.perform(root, &click(NodeId(1))));
    assert!(!tree.perform(root, &click(NodeId(777))));
    assert!(!tree.perform(&uno_element::ContentRoot::new(), &click(id)));
    assert!(!tree.perform(root, &ActionRequest { action: Action::Focus, ..click(id) }));
    root.set_root_visual(None).unwrap();
    let empty = build(&mut tree, &host);
    assert_eq!(empty.nodes.len(), 1);
    assert_eq!(empty.focus, NodeId(1));
    assert!(!tree.perform(root, &click(id)));
    assert_eq!(CLICKS.get(), 1);
}

#[cfg(windows)]
#[test]
#[should_panic(expected = "TreeUpdate includes duplicate child")]
fn adapter_rejects_duplicate_child() {
    let host = show(&Button::create());
    let mut update = build(&mut AccessTree::new(), &host);
    let child = update.nodes[1].0;
    update.nodes[0].1.push_child(child);
    Reader::default().take(update);
}
