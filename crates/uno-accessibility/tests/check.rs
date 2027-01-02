//! Each mutation must be rejected before the adapter is allowed to read it.
mod support;

use accesskit::{Action, ActionRequest, Affine, Node, NodeId, Rect, Role, TextPosition, TextSelection,
    TreeId, TreeInfo, TreeUpdate, Uuid};
use uno_accessibility::{AccessTree, Rule, TreeFault, check::check};

const ROOT: NodeId = NodeId(1);
const CHILD: NodeId = NodeId(2);
const OTHER: NodeId = NodeId(3);
const MISSING: NodeId = NodeId(99);
const PRIVATE: &str = "private-app-text";

fn good() -> TreeUpdate {
    let mut root = Node::new(Role::Window);
    root.set_children([CHILD, OTHER]);
    root.set_label(PRIVATE);
    let mut child = Node::new(Role::Button);
    child.set_label(PRIVATE);
    child.set_controls([OTHER]);
    let mut other = Node::new(Role::Label);
    other.set_value(PRIVATE);
    TreeUpdate {
        nodes: vec![(ROOT, root), (CHILD, child), (OTHER, other)],
        tree: Some(TreeInfo::new(ROOT)), tree_id: TreeId::ROOT, focus: CHILD,
    }
}

fn hand_off(update: TreeUpdate) -> Result<(), TreeFault> {
    check(&update)?;
    #[cfg(windows)]
    support::Reader::default().take(update);
    Ok(())
}

fn refuses(rule: Rule, node: NodeId, change: impl FnOnce(&mut TreeUpdate)) {
    let mut update = good();
    change(&mut update);
    let count = update.nodes.len();
    // A failed check must not reach the actual Windows adapter, even if the
    // adapter itself would accept the malformed property.
    let fault = check(&update).expect_err("invalid update accepted");
    assert_eq!(fault, TreeFault { rule, node: node.0, count });
    assert_eq!(fault.to_string(), format!("{rule:?} node={} count={count}", node.0));
    assert!(!format!("{fault:?}").contains(PRIVATE));
    assert_eq!(hand_off(update), Err(fault));
}

#[test]
fn valid_tree_reaches_the_adapter() {
    hand_off(good()).unwrap();
}

#[test]
fn root_metadata_and_grafts() {
    let subtree = TreeId(Uuid::from_u128(123));
    refuses(Rule::Root, NodeId(0), |u| u.tree = None);
    refuses(Rule::Root, MISSING, |u| u.tree = Some(TreeInfo::new(MISSING)));
    refuses(Rule::Root, ROOT, |u| u.tree_id = subtree);
    refuses(Rule::Root, CHILD, |u| u.nodes[1].1.set_tree_id(TreeId::ROOT));
    refuses(Rule::Root, CHILD, |u| u.nodes[1].1.set_tree_id(subtree));
    refuses(Rule::Root, ROOT, |u| u.nodes[0].1.set_tree_id(subtree));
    refuses(Rule::Root, CHILD, |u| {
        u.nodes[1].1.set_tree_id(subtree);
        u.nodes[2].1.set_tree_id(subtree);
    });
}

#[test]
fn each_node_and_child_occurs_once() {
    refuses(Rule::Once, CHILD, |u| u.nodes.push(u.nodes[1].clone()));
    refuses(Rule::Once, CHILD, |u| u.nodes[0].1.push_child(CHILD));
    refuses(Rule::Once, OTHER, |u| u.nodes[1].1.push_child(OTHER));
}

#[test]
fn missing_disconnected_cyclic_and_unfocused_nodes() {
    refuses(Rule::Whole, MISSING, |u| u.nodes[0].1.push_child(MISSING));
    refuses(Rule::Whole, OTHER, |u| u.nodes[0].1.set_children([CHILD]));
    refuses(Rule::Whole, ROOT, |u| u.nodes[1].1.push_child(ROOT));
    refuses(Rule::Whole, ROOT, |u| {
        u.nodes[0].1.clear_children();
        u.nodes[1].1.push_child(OTHER);
        u.nodes[2].1.push_child(CHILD);
    });
    refuses(Rule::Focus, MISSING, |u| u.focus = MISSING);
}

#[test]
fn all_relations_are_local() {
    let invalid: &[fn(&mut Node)] = &[
        |n| n.set_controls([OTHER, MISSING]),
        |n| n.set_labelled_by([MISSING]),
        |n| n.set_described_by([MISSING]),
        |n| n.set_details([MISSING]),
        |n| n.set_flow_to([MISSING]),
        |n| n.set_owns([MISSING]),
        |n| n.set_radio_group([MISSING]),
        |n| n.set_active_descendant(MISSING),
        |n| n.set_error_message(MISSING),
        |n| n.set_in_page_link_target(MISSING),
        |n| n.set_member_of(MISSING),
        |n| n.set_next_on_line(MISSING),
        |n| n.set_previous_on_line(MISSING),
        |n| n.set_popup_for(MISSING),
        |n| {
            let anchor = TextPosition { node: MISSING, character_index: 0 };
            n.set_text_selection(TextSelection { anchor, focus: anchor });
        },
    ];
    for change in invalid {
        refuses(Rule::References, MISSING, |u| change(&mut u.nodes[1].1));
    }
}

#[test]
fn nonfinite_geometry_scroll_range_and_text() {
    let invalid: &[fn(&mut Node)] = &[
        |n| n.set_bounds(Rect::new(0.0, 0.0, f64::NAN, 1.0)),
        |n| n.set_transform(Affine::new([0.0, 1.0, 1.0, 0.0, f64::INFINITY, 0.0])),
        |n| n.set_scroll_x(f64::NAN),
        |n| n.set_scroll_x_min(f64::NEG_INFINITY),
        |n| n.set_scroll_x_max(f64::INFINITY),
        |n| n.set_scroll_y(f64::NAN),
        |n| n.set_scroll_y_min(f64::NEG_INFINITY),
        |n| n.set_scroll_y_max(f64::INFINITY),
        |n| n.set_numeric_value(f64::NAN),
        |n| n.set_min_numeric_value(f64::NEG_INFINITY),
        |n| n.set_max_numeric_value(f64::INFINITY),
        |n| n.set_numeric_value_step(f64::NAN),
        |n| n.set_numeric_value_jump(f64::NAN),
        |n| n.set_font_size(f32::INFINITY),
        |n| n.set_font_weight(f32::NAN),
        |n| n.set_character_positions([0.0, f32::NAN]),
        |n| n.set_character_widths([f32::INFINITY]),
    ];
    for change in invalid {
        refuses(Rule::Numbers, CHILD, |u| change(&mut u.nodes[1].1));
    }
}

#[test]
fn deep_tree_at_the_limit_and_one_beyond() {
    let mut update = good();
    update.nodes[0].1.set_children([CHILD]);
    for i in 3..=100_000 {
        update.nodes[i - 2].1.push_child(NodeId(i as u64));
        if i > 3 {
            update.nodes.push((NodeId(i as u64), Node::new(Role::Group)));
        }
    }
    check(&update).unwrap();
    update.nodes.last_mut().unwrap().1.push_child(NodeId(100_001));
    update.nodes.push((NodeId(100_001), Node::new(Role::Group)));
    assert_eq!(check(&update), Err(TreeFault { rule: Rule::Limit, node: 0, count: 100_001 }));
}

#[test]
fn failed_update_keeps_the_previous_action_targets() {
    let host = support::show(&support::named(uno_element::Button::create(), PRIVATE));
    let mut tree = AccessTree::new();
    let id = support::find(&support::build(&mut tree, &host), PRIVATE).0;
    let request = ActionRequest { target_tree: TreeId::ROOT, action: Action::Click, target_node: id, data: None };
    // A different window must not replace the current entries on failure.
    let other = support::show(&uno_element::Button::create());
    for scale in [f64::NAN, 0.0, -1.0, f64::MAX] {
        let result = support::try_build(&mut tree, &other, scale);
        assert!(matches!(result, Err(TreeFault { rule: Rule::Numbers, .. })), "scale {scale}");
        assert!(tree.perform(host.content_root(), &request));
        assert!(!tree.perform(other.content_root(), &request));
    }
}

#[test]
fn endless_chain_of_new_ownerless_peers_stops_at_the_limit() {
    use uno_element::Panel;
    use uno_element::automation::{AutomationPeer, AutomationPeerOverrides};
    use uno_meta::{metadata_api::TypeIndex, tables::{TYPE_AUTOMATIONPEER, TYPE_PANEL}};
    use uno_props::ClassVTable;

    static CHILDREN: AutomationPeerOverrides = AutomationPeerOverrides {
        get_children_core: Some(|_| Ok(vec![AutomationPeer::create_with_vtable(&PEER)])),
        ..AutomationPeerOverrides::NONE
    };
    static PEER: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_AUTOMATIONPEER),
        base: Some(AutomationPeer::class_vtable()),
        overrides: Some(&CHILDREN),
        ..ClassVTable::EMPTY
    };
    static PANEL: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_PANEL),
        base: Some(Panel::class_vtable()),
        on_create_automation_peer: Some(|_| Some(AutomationPeer::create_with_vtable(&PEER))),
        ..ClassVTable::EMPTY
    };
    let panel = Panel::create_with_vtable(TypeIndex(TYPE_PANEL), &PANEL);
    let host = support::show(&panel);
    let mut tree = AccessTree::new();
    let result = support::try_build(&mut tree, &host, 1.0);
    assert!(matches!(result, Err(TreeFault { rule: Rule::Limit, count: 100_001, .. })));
    host.content_root().set_root_visual(None).unwrap();
    assert_eq!(support::build(&mut tree, &host).nodes.len(), 1);
}
