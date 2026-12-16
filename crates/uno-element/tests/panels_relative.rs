//! RelativePanel layout tests (LAYT-02): oracle comparison at the four scales (D-02, D-03) and
//! the translated Uno suites (D-12).

mod support;

use std::collections::HashMap;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_NAME,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_RELATIVEPANEL_ALIGNBOTTOMWITHPANEL,
    PROP_RELATIVEPANEL_ALIGNHORIZONTALCENTERWITH, PROP_RELATIVEPANEL_ALIGNHORIZONTALCENTERWITHPANEL,
    PROP_RELATIVEPANEL_ALIGNLEFTWITH, PROP_RELATIVEPANEL_ALIGNLEFTWITHPANEL,
    PROP_RELATIVEPANEL_ALIGNRIGHTWITH, PROP_RELATIVEPANEL_ALIGNRIGHTWITHPANEL,
    PROP_RELATIVEPANEL_ALIGNTOPWITH, PROP_RELATIVEPANEL_ALIGNTOPWITHPANEL,
    PROP_RELATIVEPANEL_BELOW, PROP_RELATIVEPANEL_BORDERTHICKNESS, PROP_RELATIVEPANEL_PADDING,
    PROP_RELATIVEPANEL_RIGHTOF,
};
use uno_props::{DependencyObject, Value};
use uno_types::Thickness;

use uno_element::RelativePanel;

const SCALES: [f32; 4] = [1.00, 1.25, 1.50, 1.75];

fn size(width: f32, height: f32) -> uno_types::SizeF {
    uno_types::SizeF { width, height }
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> uno_types::RectF {
    uno_types::RectF {
        x,
        y,
        width,
        height,
    }
}

fn set_attached_bool(child: &DependencyObject, property: u32, value: bool) {
    child
        .set_value(PropertyIndex(property), Value::Bool(value))
        .expect("attached bool property");
}

fn set_attached_name(child: &DependencyObject, property: u32, name: &str) {
    child
        .set_value(PropertyIndex(property), Value::Str(Rc::from(name)))
        .expect("attached name property");
}

fn set_attached_element(
    child: &DependencyObject,
    property: u32,
    target: &Strong<DependencyObject>,
) {
    child
        .set_value(PropertyIndex(property), Value::Object(target.clone()))
        .expect("attached element property");
}

fn set_name(element: &DependencyObject, name: &str) {
    element
        .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME), Value::Str(Rc::from(name)))
        .expect("Name property");
}

fn named_border(name: &str, width: f64, height: f64) -> Strong<DependencyObject> {
    let border = uno_element::Border::create();
    set_name(&border, name);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    border
}

// --- Oracle scene -----------------------------------------------------------------------

/// Builds the `relativepanel-constraints` scene: the same tree as the C# oracle scene.
fn build_constraints_scene(
    scale: f32,
) -> (
    support::TestRoot,
    HashMap<&'static str, Strong<DependencyObject>>,
) {
    support::slot_panel::clear();
    let root = support::TestRoot::new(size(220.0, 160.0), scale);
    let slot_panel = support::slot_panel::create();
    let mut nodes: HashMap<&'static str, Strong<DependencyObject>> = HashMap::new();
    nodes.insert("root", slot_panel.clone());

    let panel = RelativePanel::create();
    set_name(&panel, "panel");
    support::set_thickness(
        &panel,
        PROP_RELATIVEPANEL_BORDERTHICKNESS,
        Thickness {
            left: 1.25,
            top: 1.25,
            right: 1.25,
            bottom: 1.25,
        },
    );
    support::set_thickness(
        &panel,
        PROP_RELATIVEPANEL_PADDING,
        Thickness {
            left: 2.25,
            top: 2.25,
            right: 2.25,
            bottom: 2.25,
        },
    );

    let a = named_border("a", 30.25, 18.25);
    support::set_thickness(
        &a,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness {
            left: 1.25,
            top: 2.25,
            right: 0.0,
            bottom: 0.0,
        },
    );
    set_attached_bool(&a, PROP_RELATIVEPANEL_ALIGNLEFTWITHPANEL, true);
    set_attached_bool(&a, PROP_RELATIVEPANEL_ALIGNTOPWITHPANEL, true);
    support::append_child(&panel, &a);
    nodes.insert("a", a.clone());

    let b = named_border("b", 24.75, 14.25);
    support::set_thickness(
        &b,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness {
            left: 1.25,
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
        },
    );
    set_attached_element(&b, PROP_RELATIVEPANEL_RIGHTOF, &a);
    set_attached_name(&b, PROP_RELATIVEPANEL_ALIGNTOPWITH, "a");
    support::append_child(&panel, &b);
    nodes.insert("b", b.clone());

    let c = named_border("c", 20.25, 11.75);
    set_attached_name(&c, PROP_RELATIVEPANEL_BELOW, "b");
    set_attached_name(&c, PROP_RELATIVEPANEL_ALIGNLEFTWITH, "b");
    support::append_child(&panel, &c);
    nodes.insert("c", c.clone());

    let d = named_border("d", 28.25, 20.25);
    set_attached_bool(&d, PROP_RELATIVEPANEL_ALIGNRIGHTWITHPANEL, true);
    set_attached_bool(&d, PROP_RELATIVEPANEL_ALIGNTOPWITHPANEL, true);
    support::append_child(&panel, &d);
    nodes.insert("d", d.clone());

    let e = named_border("e", 16.25, 9.75);
    set_attached_name(&e, PROP_RELATIVEPANEL_BELOW, "d");
    set_attached_name(&e, PROP_RELATIVEPANEL_ALIGNRIGHTWITH, "d");
    support::append_child(&panel, &e);
    nodes.insert("e", e.clone());

    let f = named_border("f", 40.25, 13.75);
    support::set_thickness(
        &f,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness {
            left: 0.0,
            top: 1.25,
            right: 0.0,
            bottom: 0.0,
        },
    );
    set_attached_bool(&f, PROP_RELATIVEPANEL_ALIGNHORIZONTALCENTERWITHPANEL, true);
    set_attached_name(&f, PROP_RELATIVEPANEL_BELOW, "c");
    support::append_child(&panel, &f);
    nodes.insert("f", f.clone());

    let g = named_border("g", 22.25, 10.25);
    set_attached_bool(&g, PROP_RELATIVEPANEL_ALIGNBOTTOMWITHPANEL, true);
    set_attached_name(&g, PROP_RELATIVEPANEL_ALIGNHORIZONTALCENTERWITH, "f");
    support::append_child(&panel, &g);
    nodes.insert("g", g.clone());

    nodes.insert("panel", panel.clone());
    support::slot_panel::add(
        &slot_panel,
        panel,
        size(220.0, 160.0),
        rect(0.0, 0.0, 220.0, 160.0),
    );

    root.set_content(&slot_panel);
    (root, nodes)
}

#[test]
fn relativepanel_constraints_matches_oracle() {
    for scale in SCALES {
        let (root, nodes) = build_constraints_scene(scale);
        root.layout().expect("layout");
        let oracle = support::oracle("relativepanel-constraints", scale);
        for name in ["root", "panel", "a", "b", "c", "d", "e", "f", "g"] {
            support::assert_node(&nodes[name], &oracle, name, scale);
        }
    }
}
