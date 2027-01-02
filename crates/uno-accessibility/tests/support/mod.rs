#![allow(dead_code)]

use accesskit::{Node, NodeId, TreeUpdate};
use uno_accessibility::AccessTree;
use uno_base::Strong;
use uno_element::{Panel, StackPanel, UIElementCollection, automation::automation_properties as ap};
use uno_host_headless::HeadlessHost;
use uno_props::{DependencyObject, Value};

pub type Element = Strong<DependencyObject>;

pub fn show(content: &Element) -> HeadlessHost {
    let mut host = HeadlessHost::new(800.0, 600.0, 1.0).unwrap();
    uno_theme_fluent::install().unwrap();
    host.set_content(content.clone()).unwrap();
    host.pump_frames(4).unwrap();
    host
}

pub fn build(tree: &mut AccessTree, host: &HeadlessHost) -> TreeUpdate {
    try_build(tree, host, 1.5).expect("valid tree")
}

pub fn try_build(tree: &mut AccessTree, host: &HeadlessHost, scale: f64)
    -> Result<TreeUpdate, uno_accessibility::TreeFault>
{
    tree.update(host.content_root(), scale)
}

pub fn find(update: &TreeUpdate, name: &str) -> (NodeId, Node) {
    update.nodes.iter().find(|(_, node)| node.label().or(node.value()) == Some(name))
        .expect("named node").clone()
}

pub fn named(element: Element, name: &str) -> Element {
    ap::set_name(&element, name).unwrap();
    element
}

pub fn stack(elements: &[&Element]) -> Element {
    let panel = StackPanel::create();
    let children = Panel::children(&panel).unwrap();
    for element in elements {
        UIElementCollection::append(&children, Value::Object((*element).clone())).unwrap();
    }
    panel
}

#[cfg(windows)]
#[derive(Default)]
pub struct Reader(Option<accesskit_windows::Adapter>);

#[cfg(windows)]
impl Reader {
    pub fn take(&mut self, update: TreeUpdate) {
        use accesskit_windows::{Adapter, HWND, LPARAM, WPARAM};
        struct Handler(Option<TreeUpdate>);
        impl accesskit::ActionHandler for Handler {
            fn do_action(&mut self, _: accesskit::ActionRequest) {
                panic!("unexpected request");
            }
        }
        impl accesskit::ActivationHandler for Handler {
            fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
                self.0.take()
            }
        }

        if let Some(adapter) = &mut self.0 {
            assert!(adapter.update_if_active(|| update).is_some());
        } else {
            let mut adapter = Adapter::new(HWND::default(), true, Handler(None));
            let mut initial = Handler(Some(update));
            // Do not convert to LRESULT or raise events. Both need a real window.
            assert!(adapter.handle_wm_getobject(WPARAM(0), LPARAM(-4), &mut initial).is_some());
            assert!(initial.0.is_none());
            self.0 = Some(adapter);
        }
    }
}
