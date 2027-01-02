use accesskit::{Action, Node, Rect, Role};
use uno_element::automation::{AutomationPeer as Peer, uia_pattern_provider::*};
use crate::Element;

pub(crate) fn node(peer: &Element, scale: f64) -> Node {
    let role = match Peer::get_automation_control_type(peer) {
        Ok(0) => Role::Button,
        Ok(20) => Role::Label,
        _ => Role::Unknown,
    };
    let mut node = Node::new(role);
    if let Ok(name) = Peer::get_name(peer) {
        if role == Role::Label {
            node.set_value(name);
        } else {
            node.set_label(name);
        }
    }
    if Peer::is_enabled(peer) == Ok(false) {
        node.set_disabled();
    }
    if Peer::get_pattern(peer, PATTERN_INVOKE).ok().flatten().is_some() {
        node.add_action(Action::Click);
    }
    if let Ok(r) = Peer::get_bounding_rectangle(peer) {
        node.set_bounds(Rect::new(r.x * scale, r.y * scale, (r.x + r.width) * scale, (r.y + r.height) * scale));
    }
    node
}
