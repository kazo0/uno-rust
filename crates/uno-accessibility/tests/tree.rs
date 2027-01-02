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
    let foreign = TreeId(accesskit::Uuid::from_u128(1));
    assert!(!tree.perform(root, &ActionRequest { target_tree: foreign, ..click(id) }));
    let data = Some(accesskit::ActionData::NumericValue(1.0));
    assert!(!tree.perform(root, &ActionRequest { data, ..click(id) }));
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

use uno_element::{ContentControl, Flyout, FlyoutBase, ItemCollection, ItemsControl, MenuFlyout,
    MenuFlyoutItem, MenuFlyoutSubItem, Popup, ToolTip};
use uno_element::dialogs::content_dialog::ContentDialog;
use uno_element::dropdowns::combo_box::ComboBox;

fn unique(update: &accesskit::TreeUpdate, role: Role) -> (NodeId, &accesskit::Node) {
    let mut nodes = update.nodes.iter().filter(|(_, n)| n.role() == role);
    let (id, node) = nodes.next().unwrap_or_else(|| panic!("missing {role:?}"));
    assert!(nodes.next().is_none(), "duplicate {role:?}");
    (*id, node)
}

#[test]
fn two_popups_in_opening_order() {
    let host = show(&named(Button::create(), "Page"));
    let popups = ["First", "Second"].map(|name| {
        let popup = named(Popup::create(), name);
        Popup::set_child(&popup, Some(&Button::create())).unwrap();
        Popup::set_is_open(&popup, true).unwrap();
        popup
    });
    let update = build(&mut AccessTree::new(), &host);
    let order = ["Page", "First", "Second"].map(|name| find(&update, name).0);
    assert_eq!(update.nodes[0].1.children(), order);
    for name in ["First", "Second"] {
        assert_eq!(find(&update, name).1.role(), Role::Window); // 32
    }
    for popup in popups {
        Popup::set_is_open(&popup, false).unwrap();
    }
}

#[test]
fn flyout_tooltip_and_submenu_are_in_their_popup_branches() {
    let target = named(Button::create(), "Target");
    let mut host = show(&target);
    let mut tree = AccessTree::new();
    let flyout = Flyout::create();
    Flyout::set_content(&flyout, Value::Object(named(Button::create(), "Save"))).unwrap();
    FlyoutBase::show_at(&flyout, &target).unwrap();
    host.pump_frames(3).unwrap();
    let update = build(&mut tree, &host);
    let (_, pane) = unique(&update, Role::Pane);
    assert!(pane.supports_action(Action::Click));
    let save = find(&update, "Save").0;
    let (_, scroll) = unique(&update, Role::ScrollView);
    assert_eq!(scroll.children(), [save]);
    assert_eq!(pane.children(), [unique(&update, Role::ScrollView).0]);
    let close = find(&update, "Close").1;
    assert!(close.role() == Role::Button && close.supports_action(Action::Click));
    FlyoutBase::hide(&flyout);
    host.pump_frames(12).unwrap();

    let tip = named(ToolTip::create(), "Tip");
    ToolTip::set_placement_target(&tip, Some(&target)).unwrap();
    ToolTip::set_is_open(&tip, true).unwrap();
    host.pump_frames(2).unwrap();
    let update = build(&mut tree, &host);
    assert_eq!(unique(&update, Role::Tooltip).0, find(&update, "Tip").0); // 22
    ToolTip::set_is_open(&tip, false).unwrap();

    let menu = MenuFlyout::create();
    let sub = named(MenuFlyoutSubItem::create(), "More");
    ItemCollection::append(&MenuFlyoutSubItem::items(&sub), Value::Object(named(MenuFlyoutItem::create(), "Child")));
    ItemCollection::append(&MenuFlyout::items(&menu), Value::Object(sub.clone()));
    FlyoutBase::show_at(&menu, &target).unwrap();
    host.pump_frames(3).unwrap();
    MenuFlyoutSubItem::open(&sub);
    host.pump_frames(3).unwrap();
    let update = build(&mut tree, &host);
    let menus: Vec<_> = update.nodes.iter().filter(|(_, n)| n.role() == Role::Menu).collect();
    assert_eq!(menus.len(), 2);
    let (more, item) = find(&update, "More");
    assert_eq!(item.is_expanded(), Some(true));
    assert_eq!(menus[0].1.children(), [more]);
    assert_eq!(menus[1].1.children(), [find(&update, "Child").0]);
    FlyoutBase::hide(&menu);
}

#[test]
fn modal_dialog_allows_its_own_combo_and_later_popup() {
    let mut host = show(&named(Button::create(), "Outside"));
    let mut tree = AccessTree::new();
    let dialog = ContentDialog::create();
    ContentDialog::set_title(&dialog, Value::Str("Options".into())).unwrap();
    let combo = named(ComboBox::create(), "Inside");
    ItemCollection::append(&ItemsControl::items(&combo), Value::Str("Blue".into()));
    ContentControl::set_content(&dialog, Value::Object(combo.clone())).unwrap();
    let _operation = ContentDialog::show_async(&dialog).unwrap();
    host.pump_frames(20).unwrap();
    ComboBox::set_is_drop_down_open(&combo, true).unwrap();
    host.pump_frames(5).unwrap();
    let update = build(&mut tree, &host);
    let (id, node) = unique(&update, Role::Dialog);
    assert!(node.is_modal());
    assert_eq!(node.label(), Some("Options"));
    let outside = find(&update, "Outside").0;
    assert!(tree.behind_dialog(outside));
    assert!(!tree.perform(host.content_root(), &click(outside)));
    assert!(!tree.behind_dialog(id));
    let (inside, combo_node) = unique(&update, Role::ComboBox);
    assert_eq!(combo_node.is_expanded(), Some(true));
    let (item, _) = unique(&update, Role::ListBoxOption);
    assert!(combo_node.children().contains(&item));
    assert!(!tree.behind_dialog(inside) && !tree.behind_dialog(item));
    for (id, _) in update.nodes.iter().skip_while(|(_, n)| n.role() != Role::Dialog) {
        assert!(!tree.behind_dialog(*id));
    }
    ComboBox::set_is_drop_down_open(&combo, false).unwrap();
    ContentDialog::hide(&dialog);
    host.pump_frames(30).unwrap();
    let update = build(&mut tree, &host);
    assert!(update.nodes.iter().all(|(id, n)| !tree.behind_dialog(*id) && n.role() != Role::Dialog));
}

#[test]
fn focus_falls_back_to_nearest_exposed_ancestor() {
    use uno_element::automation::AutomationPeerOverrides;
    use uno_meta::metadata_api::TypeIndex;
    use uno_props::ClassVTable;
    static LEAF: AutomationPeerOverrides = AutomationPeerOverrides {
        get_children_core: Some(|_| Ok(Vec::new())),
        ..AutomationPeerOverrides::NONE
    };
    static PEER: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_FRAMEWORKELEMENTAUTOMATIONPEER),
        base: Some(Fe::class_vtable()),
        overrides: Some(&LEAF),
        ..ClassVTable::EMPTY
    };
    static PANEL: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_PANEL),
        base: Some(Panel::class_vtable()),
        for_each_child: Panel::class_vtable().for_each_child,
        on_create_automation_peer: Some(|owner| Some(Fe::create_with_vtable(owner, &PEER))),
        ..ClassVTable::EMPTY
    };
    let parent = Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &PANEL);
    let button = Button::create();
    UIElementCollection::append(&Panel::children(&parent).unwrap(), Value::Object(stack(&[&button]))).unwrap();
    let host = show(&named(parent, "Group"));
    assert!(UIElement::focus(&button, FocusState::Keyboard));
    let update = build(&mut AccessTree::new(), &host);
    assert_eq!(update.nodes.len(), 2);
    assert_eq!(update.focus, find(&update, "Group").0);
}
