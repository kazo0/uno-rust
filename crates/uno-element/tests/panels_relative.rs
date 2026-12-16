//! RelativePanel layout tests (LAYT-02): oracle comparison at the four scales (D-02, D-03) and
//! the translated Uno suites (D-12).

mod support;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use uno_base::Strong;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_NAME,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_RELATIVEPANEL_ALIGNBOTTOMWITHPANEL,
    PROP_RELATIVEPANEL_ALIGNHORIZONTALCENTERWITH, PROP_RELATIVEPANEL_ALIGNHORIZONTALCENTERWITHPANEL,
    PROP_RELATIVEPANEL_ALIGNLEFTWITH, PROP_RELATIVEPANEL_ALIGNLEFTWITHPANEL,
    PROP_RELATIVEPANEL_ALIGNRIGHTWITH, PROP_RELATIVEPANEL_ALIGNRIGHTWITHPANEL,
    PROP_RELATIVEPANEL_ALIGNTOPWITH, PROP_RELATIVEPANEL_ALIGNTOPWITHPANEL,
    PROP_RELATIVEPANEL_ALIGNVERTICALCENTERWITHPANEL,
    PROP_RELATIVEPANEL_BELOW, PROP_RELATIVEPANEL_BORDERTHICKNESS, PROP_RELATIVEPANEL_LEFTOF,
    PROP_RELATIVEPANEL_PADDING, PROP_RELATIVEPANEL_RIGHTOF, PROP_UIELEMENT_VISIBILITY,
    TYPE_FRAMEWORKELEMENT,
};
use uno_props::{ClassVTable, DependencyObject, Value};
use uno_types::{RectF, SizeF, Thickness};

use uno_element::{
    FrameworkElement, LayoutError, Panel, RPGraph, RPNode, RelativePanel, UIElement,
    UIElementCollection,
};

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

// --- Fixed-size measured control ---------------------------------------------------------

thread_local! {
    static FIXED_SIZES: RefCell<HashMap<usize, SizeF>> = RefCell::new(HashMap::new());
}

fn address(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
}

static FIXED_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_FRAMEWORKELEMENT),
    base: Some(FrameworkElement::class_vtable()),
    measure_override: Some(fixed_measure),
    arrange_override: Some(fixed_arrange),
    ..ClassVTable::EMPTY
};

fn fixed_measure(element: &DependencyObject, _available: SizeF) -> SizeF {
    FIXED_SIZES.with(|sizes| sizes.borrow().get(&address(element)).copied().unwrap_or_default())
}

fn fixed_arrange(_element: &DependencyObject, final_size: RectF) -> SizeF {
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

/// A FrameworkElement whose MeasureOverride returns a fixed size (the Rust counterpart of the
/// `RelativePanelMeasuredControl` / `m_desiredSize` elements in Uno's tests).
fn fixed_element(width: f32, height: f32) -> Strong<DependencyObject> {
    let element = DependencyObject::with_type(TypeIndex(TYPE_FRAMEWORKELEMENT), &FIXED_VTABLE);
    FIXED_SIZES.with(|sizes| {
        sizes.borrow_mut().insert(
            address(&element),
            SizeF { width, height },
        );
    });
    element
}

// --- Edge cases (Task 2) ----------------------------------------------------------------

fn panel_with_children(
    window: SizeF,
    children: Vec<(&'static str, Strong<DependencyObject>)>,
) -> (
    support::TestRoot,
    Strong<DependencyObject>,
    HashMap<&'static str, Strong<DependencyObject>>,
) {
    support::slot_panel::clear();
    let root = support::TestRoot::new(window, 1.0);
    let slot_panel = support::slot_panel::create();
    let panel = RelativePanel::create();
    let mut nodes = HashMap::new();
    for (name, child) in children {
        set_name(&child, name);
        support::append_child(&panel, &child);
        nodes.insert(name, child);
    }
    support::slot_panel::add(
        &slot_panel,
        panel.clone(),
        window,
        rect(0.0, 0.0, window.width, window.height),
    );
    root.set_content(&slot_panel);
    (root, panel, nodes)
}

/// `RPGraph.cpp:1107-1117` (`AG_E_RELATIVEPANEL_CIRCULAR_DEP`): mutual and self constraints
/// report `LayoutError::RelativePanelCircularDependency` and never hang (T-03-38).
#[test]
fn circular_dependency_errors_without_hanging() {
    // A LeftOf B, B LeftOf A.
    let a = fixed_element(40.0, 20.0);
    let b = fixed_element(40.0, 20.0);
    set_attached_name(&a, PROP_RELATIVEPANEL_LEFTOF, "b");
    set_attached_name(&b, PROP_RELATIVEPANEL_LEFTOF, "a");
    let (root, _panel, _nodes) = panel_with_children(
        size(200.0, 100.0),
        vec![("a", a), ("b", b)],
    );
    assert_eq!(
        root.layout(),
        Err(LayoutError::RelativePanelCircularDependency),
        "mutual circular constraint"
    );

    // A LeftOf A (the edge-probe self-reference case).
    let self_ref = fixed_element(40.0, 20.0);
    set_attached_name(&self_ref, PROP_RELATIVEPANEL_LEFTOF, "a");
    let (root, _panel, _nodes) =
        panel_with_children(size(200.0, 100.0), vec![("a", self_ref)]);
    assert_eq!(
        root.layout(),
        Err(LayoutError::RelativePanelCircularDependency),
        "self circular constraint"
    );
}

/// `RPGraph.cpp:252-325`: a constraint naming no child (`AG_E_RELATIVEPANEL_NAME_NOT_FOUND`) or
/// referencing an element outside the panel (`AG_E_RELATIVEPANEL_REF_NOT_FOUND`) is a WinUI
/// error, reported as a `LayoutError` instead of hanging or panicking.
#[test]
fn constraint_outside_panel_errors() {
    let a = fixed_element(40.0, 20.0);
    set_attached_name(&a, PROP_RELATIVEPANEL_LEFTOF, "missing");
    let (root, _panel, _nodes) = panel_with_children(size(200.0, 100.0), vec![("a", a)]);
    assert_eq!(
        root.layout(),
        Err(LayoutError::RelativePanelNameNotFound),
        "unknown sibling name"
    );

    let outside = named_border("outside", 20.0, 10.0);
    let b = fixed_element(40.0, 20.0);
    set_attached_element(&b, PROP_RELATIVEPANEL_RIGHTOF, &outside);
    let (root, _panel, _nodes) = panel_with_children(size(200.0, 100.0), vec![("b", b)]);
    assert_eq!(
        root.layout(),
        Err(LayoutError::RelativePanelReferenceNotFound),
        "element reference outside the panel"
    );
}

/// A collapsed child still takes part in the graph (WinUI `CUIElement::Measure` gives it 0x0
/// desired size); a sibling constrained to it positions against its zero-size arrange rect.
#[test]
fn collapsed_siblings_participate() {
    let a = fixed_element(100.0, 50.0);
    support::set_enum(&a, PROP_UIELEMENT_VISIBILITY, 1);
    set_attached_bool(&a, PROP_RELATIVEPANEL_ALIGNLEFTWITHPANEL, true);
    set_attached_bool(&a, PROP_RELATIVEPANEL_ALIGNTOPWITHPANEL, true);

    let b = fixed_element(40.0, 20.0);
    set_attached_name(&b, PROP_RELATIVEPANEL_RIGHTOF, "a");
    set_attached_name(&b, PROP_RELATIVEPANEL_ALIGNTOPWITH, "a");

    let c = fixed_element(30.0, 15.0);
    set_attached_name(&c, PROP_RELATIVEPANEL_BELOW, "a");
    set_attached_name(&c, PROP_RELATIVEPANEL_ALIGNLEFTWITH, "a");

    let (root, _panel, nodes) =
        panel_with_children(size(200.0, 100.0), vec![("a", a), ("b", b), ("c", c)]);
    root.layout().expect("layout");

    assert_eq!(
        UIElement::desired_size(&nodes["a"]),
        size(0.0, 0.0),
        "collapsed child desired size"
    );
    assert_eq!(
        UIElement::desired_size(&nodes["b"]),
        size(40.0, 20.0),
        "visible sibling desired size"
    );
    let offset_b = UIElement::layout_offset(&nodes["b"]);
    assert_eq!(
        (offset_b.x, offset_b.y),
        (0.0, 0.0),
        "RightOf a collapsed sibling starts at its zero-width right edge"
    );
    let offset_c = UIElement::layout_offset(&nodes["c"]);
    assert_eq!(
        (offset_c.x, offset_c.y),
        (0.0, 0.0),
        "Below a collapsed sibling starts at its zero-height bottom edge"
    );
}

// --- Translated Uno RuntimeTests Given_RelativePanel.cs ---------------------------------

thread_local! {
    static PADDING_SUT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

extern "C" fn on_padding_size_changed(
    _ctx: *mut std::ffi::c_void,
    _sender: &DependencyObject,
    _args: &mut uno_element::RoutedEventArgs,
) {
    PADDING_SUT.with(|cell| {
        if let Some(sut) = cell.borrow().as_ref() {
            support::set_thickness(
                sut,
                PROP_RELATIVEPANEL_PADDING,
                Thickness {
                    left: 0.0,
                    top: 200.0,
                    right: 0.0,
                    bottom: 0.0,
                },
            );
        }
    });
}

/// `Given_RelativePanel.When_Padding_Set_In_SizeChanged` (RuntimeTests Given_RelativePanel.cs:22-47).
#[test]
fn when_padding_set_in_size_changed() {
    let root = support::TestRoot::new(size(200.0, 200.0), 1.0);
    let sut = RelativePanel::create();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    let border = uno_element::Border::create();
    let inner = uno_element::Border::create();
    uno_element::Border::set_child(&border, Some(&inner)).expect("border child");
    support::append_child(&sut, &border);
    PADDING_SUT.with(|cell| *cell.borrow_mut() = Some(sut.clone()));
    UIElement::add_handler(
        &sut,
        FrameworkElement::SIZE_CHANGED,
        on_padding_size_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    root.set_content(&sut);
    root.layout().expect("layout");
    assert_eq!(
        UIElement::layout_offset(&border).y,
        200.0,
        "child offset Y after padding set in SizeChanged"
    );
    PADDING_SUT.with(|cell| *cell.borrow_mut() = None);
}

fn assert_centered_child(horizontal: bool, vertical: bool, expected: (f32, f32)) {
    let root = support::TestRoot::new(size(300.0, 300.0), 1.0);
    let sut = RelativePanel::create();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
    let child = fixed_element(100.0, 100.0);
    if horizontal {
        set_attached_bool(&child, PROP_RELATIVEPANEL_ALIGNHORIZONTALCENTERWITHPANEL, true);
    }
    if vertical {
        set_attached_bool(&child, PROP_RELATIVEPANEL_ALIGNVERTICALCENTERWITHPANEL, true);
    }
    support::append_child(&sut, &child);
    root.set_content(&sut);
    root.layout().expect("layout");
    let offset = UIElement::layout_offset(&child);
    assert_eq!((offset.x, offset.y), expected, "child relative bounds");
    assert_eq!(UIElement::render_size(&child), size(100.0, 100.0), "child render size");
}

/// `Given_RelativePanel.When_Child_Aligns_Horizontal_Center_With_Panel` (RuntimeTests
/// Given_RelativePanel.cs:50-68).
#[test]
fn when_child_aligns_horizontal_center_with_panel() {
    assert_centered_child(true, false, (100.0, 0.0));
}

/// `Given_RelativePanel.When_Child_Aligns_Vertical_Center_With_Panel` (RuntimeTests
/// Given_RelativePanel.cs:71-89).
#[test]
fn when_child_aligns_vertical_center_with_panel() {
    assert_centered_child(false, true, (0.0, 100.0));
}

/// `Given_RelativePanel.When_Child_Aligns_Two_Directions_Center_With_Panel` (RuntimeTests
/// Given_RelativePanel.cs:92-111).
#[test]
fn when_child_aligns_two_directions_center_with_panel() {
    assert_centered_child(true, true, (100.0, 100.0));
}

// --- Translated Uno UnitTests RelativePanelTests/Given_RelativePanel.cs ------------------

/// `Given_RelativePanel.When_Empty_And_MeasuredEmpty` (UnitTests
/// Windows_UI_XAML_Controls/RelativePanelTests/Given_RelativePanel.cs:13-22).
#[test]
fn when_empty_and_measured_empty() {
    let sut = RelativePanel::create();
    UIElement::measure(&sut, size(0.0, 0.0));
    UIElement::arrange(&sut, rect(0.0, 0.0, 0.0, 0.0));
    assert_eq!(UIElement::desired_size(&sut), size(0.0, 0.0), "desired size");
    let children = Panel::children(&sut).expect("panel children");
    assert_eq!(UIElementCollection::size(&children), 0, "no children");
}

// --- Translated Uno RuntimeTests RelativePanelUnitTests.cs ------------------------------

fn add_node_to_graph(graph: &mut RPGraph, width: f32, height: f32) -> usize {
    let element = fixed_element(width, height);
    graph.add_node(RPNode::new(element))
}

fn assert_node_rects(graph: &RPGraph, index: usize, measure: RectF, arrange: RectF, label: &str) {
    let node = graph.node(index);
    assert_eq!(node.measure_rect, measure, "{label} measureRect");
    assert_eq!(node.arrange_rect, arrange, "{label} arrangeRect");
}

fn measure_desired_arrange(graph: &mut RPGraph, available: SizeF, final_rect: RectF) -> SizeF {
    graph.measure_nodes(available).expect("measure nodes");
    let panel_size = graph.calculate_desired_size();
    graph.arrange_nodes(final_rect);
    panel_size
}

/// `RelativePanelUnitTests.VerifyHorizontalDependencyResolution` (RelativePanelUnitTests.cs:34-67).
#[test]
fn verify_horizontal_dependency_resolution() {
    let available = size(2000.0, 2000.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node1 = add_node_to_graph(&mut graph, 300.0, 100.0);
    graph.node_mut(node0).set_align_horizontal_center_with_constraint(Some(node1));
    graph.node_mut(node1).set_align_top_with_panel_constraint(true);

    let final_rect = rect(0.0, 0.0, 300.0, 100.0);
    let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
    assert_eq!(panel_size.width, final_rect.width, "panel width");
    assert_eq!(panel_size.height, final_rect.height, "panel height");
    assert_node_rects(&graph, node0, rect(0.0, 0.0, 300.0, 100.0), rect(100.0, 0.0, 100.0, 100.0), "node0");
    assert_node_rects(&graph, node1, rect(0.0, 0.0, 300.0, 100.0), rect(0.0, 0.0, 300.0, 100.0), "node1");
}

/// `RelativePanelUnitTests.VerifyVerticalDependencyResolution` (RelativePanelUnitTests.cs:69-102).
#[test]
fn verify_vertical_dependency_resolution() {
    let available = size(2000.0, 2000.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node1 = add_node_to_graph(&mut graph, 100.0, 300.0);
    graph.node_mut(node0).set_align_vertical_center_with_constraint(Some(node1));
    graph.node_mut(node1).set_align_top_with_panel_constraint(true);

    let final_rect = rect(0.0, 0.0, 100.0, 300.0);
    let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
    assert_eq!(panel_size.width, final_rect.width, "panel width");
    assert_eq!(panel_size.height, final_rect.height, "panel height");
    assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 300.0), rect(0.0, 100.0, 100.0, 100.0), "node0");
    assert_node_rects(&graph, node1, rect(0.0, 0.0, 100.0, 300.0), rect(0.0, 0.0, 100.0, 300.0), "node1");
}

/// `RelativePanelUnitTests.VerifyDownwardPrecedence` (RelativePanelUnitTests.cs:104-247).
#[test]
fn verify_downward_precedence() {
    let available = size(2000.0, 2000.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node2 = add_node_to_graph(&mut graph, 100.0, 50.0);

    graph.node_mut(node0).set_align_top_with_panel_constraint(true);
    graph.node_mut(node1).set_below_constraint(Some(node0));
    graph.node_mut(node2).set_align_vertical_center_with_panel_constraint(true);
    graph.node_mut(node2).set_below_constraint(Some(node1));
    graph.node_mut(node2).set_align_vertical_center_with_constraint(Some(node1));
    graph.node_mut(node2).set_align_top_with_constraint(Some(node1));
    graph.node_mut(node2).set_align_top_with_panel_constraint(true);

    {
        let final_rect = rect(0.0, 0.0, 100.0, 200.0);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 1 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 1 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 200.0), rect(0.0, 0.0, 100.0, 100.0), "case 1 node0");
        assert_node_rects(&graph, node1, rect(0.0, 100.0, 100.0, 100.0), rect(0.0, 100.0, 100.0, 100.0), "case 1 node1");
        assert_node_rects(&graph, node2, rect(0.0, 0.0, 100.0, 200.0), rect(0.0, 0.0, 100.0, 50.0), "case 1 node2");
    }
    {
        let final_rect = rect(0.0, 0.0, 100.0, 200.0);
        graph.node_mut(node2).set_align_top_with_panel_constraint(false);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 2 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 2 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 200.0), rect(0.0, 0.0, 100.0, 100.0), "case 2 node0");
        assert_node_rects(&graph, node1, rect(0.0, 100.0, 100.0, 100.0), rect(0.0, 100.0, 100.0, 100.0), "case 2 node1");
        assert_node_rects(&graph, node2, rect(0.0, 100.0, 100.0, 100.0), rect(0.0, 100.0, 100.0, 50.0), "case 2 node2");
    }
    {
        let final_rect = rect(0.0, 0.0, 100.0, 200.0);
        graph.node_mut(node2).set_align_top_with_constraint(None);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 3 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 3 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 200.0), rect(0.0, 0.0, 100.0, 100.0), "case 3 node0");
        assert_node_rects(&graph, node1, rect(0.0, 100.0, 100.0, 100.0), rect(0.0, 100.0, 100.0, 100.0), "case 3 node1");
        assert_node_rects(&graph, node2, rect(0.0, 100.0, 100.0, 100.0), rect(0.0, 125.0, 100.0, 50.0), "case 3 node2");
    }
    {
        let final_rect = rect(0.0, 0.0, 100.0, 250.0);
        graph.node_mut(node2).set_align_vertical_center_with_constraint(None);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 4 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 4 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 250.0), rect(0.0, 0.0, 100.0, 100.0), "case 4 node0");
        assert_node_rects(&graph, node1, rect(0.0, 100.0, 100.0, 150.0), rect(0.0, 100.0, 100.0, 100.0), "case 4 node1");
        assert_node_rects(&graph, node2, rect(0.0, 200.0, 100.0, 50.0), rect(0.0, 200.0, 100.0, 50.0), "case 4 node2");
    }
    {
        let final_rect = rect(0.0, 0.0, 100.0, 200.0);
        graph.node_mut(node2).set_below_constraint(None);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 5 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 5 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 200.0), rect(0.0, 0.0, 100.0, 100.0), "case 5 node0");
        assert_node_rects(&graph, node1, rect(0.0, 100.0, 100.0, 100.0), rect(0.0, 100.0, 100.0, 100.0), "case 5 node1");
        assert_node_rects(&graph, node2, rect(0.0, 0.0, 100.0, 200.0), rect(0.0, 75.0, 100.0, 50.0), "case 5 node2");
    }
}

/// `RelativePanelUnitTests.VerifyUpwardPrecedence` (RelativePanelUnitTests.cs:249-392).
#[test]
fn verify_upward_precedence() {
    let available = size(2000.0, 2000.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node2 = add_node_to_graph(&mut graph, 100.0, 50.0);

    graph.node_mut(node0).set_align_bottom_with_panel_constraint(true);
    graph.node_mut(node1).set_above_constraint(Some(node0));
    graph.node_mut(node2).set_align_vertical_center_with_panel_constraint(true);
    graph.node_mut(node2).set_above_constraint(Some(node1));
    graph.node_mut(node2).set_align_vertical_center_with_constraint(Some(node1));
    graph.node_mut(node2).set_align_bottom_with_constraint(Some(node1));
    graph.node_mut(node2).set_align_bottom_with_panel_constraint(true);

    {
        let final_rect = rect(0.0, 0.0, 100.0, 200.0);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 1 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 1 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 200.0), rect(0.0, 100.0, 100.0, 100.0), "case 1 node0");
        assert_node_rects(&graph, node1, rect(0.0, 0.0, 100.0, 100.0), rect(0.0, 0.0, 100.0, 100.0), "case 1 node1");
        assert_node_rects(&graph, node2, rect(0.0, 0.0, 100.0, 200.0), rect(0.0, 150.0, 100.0, 50.0), "case 1 node2");
    }
    {
        let final_rect = rect(0.0, 0.0, 100.0, 200.0);
        graph.node_mut(node2).set_align_bottom_with_panel_constraint(false);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 2 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 2 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 200.0), rect(0.0, 100.0, 100.0, 100.0), "case 2 node0");
        assert_node_rects(&graph, node1, rect(0.0, 0.0, 100.0, 100.0), rect(0.0, 0.0, 100.0, 100.0), "case 2 node1");
        assert_node_rects(&graph, node2, rect(0.0, 0.0, 100.0, 100.0), rect(0.0, 50.0, 100.0, 50.0), "case 2 node2");
    }
    {
        let final_rect = rect(0.0, 0.0, 100.0, 200.0);
        graph.node_mut(node2).set_align_bottom_with_constraint(None);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 3 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 3 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 200.0), rect(0.0, 100.0, 100.0, 100.0), "case 3 node0");
        assert_node_rects(&graph, node1, rect(0.0, 0.0, 100.0, 100.0), rect(0.0, 0.0, 100.0, 100.0), "case 3 node1");
        assert_node_rects(&graph, node2, rect(0.0, 0.0, 100.0, 100.0), rect(0.0, 25.0, 100.0, 50.0), "case 3 node2");
    }
    {
        let final_rect = rect(0.0, 0.0, 100.0, 250.0);
        graph.node_mut(node2).set_align_vertical_center_with_constraint(None);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 4 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 4 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 250.0), rect(0.0, 150.0, 100.0, 100.0), "case 4 node0");
        assert_node_rects(&graph, node1, rect(0.0, 0.0, 100.0, 150.0), rect(0.0, 50.0, 100.0, 100.0), "case 4 node1");
        assert_node_rects(&graph, node2, rect(0.0, 0.0, 100.0, 50.0), rect(0.0, 0.0, 100.0, 50.0), "case 4 node2");
    }
    {
        let final_rect = rect(0.0, 0.0, 100.0, 200.0);
        graph.node_mut(node2).set_above_constraint(None);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 5 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 5 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 200.0), rect(0.0, 100.0, 100.0, 100.0), "case 5 node0");
        assert_node_rects(&graph, node1, rect(0.0, 0.0, 100.0, 100.0), rect(0.0, 0.0, 100.0, 100.0), "case 5 node1");
        assert_node_rects(&graph, node2, rect(0.0, 0.0, 100.0, 200.0), rect(0.0, 75.0, 100.0, 50.0), "case 5 node2");
    }
}

/// `RelativePanelUnitTests.VerifyRightwardPrecedence` (RelativePanelUnitTests.cs:394-537).
#[test]
fn verify_rightward_precedence() {
    let available = size(2000.0, 2000.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node2 = add_node_to_graph(&mut graph, 50.0, 100.0);

    graph.node_mut(node0).set_align_left_with_panel_constraint(true);
    graph.node_mut(node1).set_right_of_constraint(Some(node0));
    graph.node_mut(node2).set_align_horizontal_center_with_panel_constraint(true);
    graph.node_mut(node2).set_right_of_constraint(Some(node1));
    graph.node_mut(node2).set_align_horizontal_center_with_constraint(Some(node1));
    graph.node_mut(node2).set_align_left_with_constraint(Some(node1));
    graph.node_mut(node2).set_align_left_with_panel_constraint(true);

    {
        let final_rect = rect(0.0, 0.0, 200.0, 100.0);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 1 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 1 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 200.0, 100.0), rect(0.0, 0.0, 100.0, 100.0), "case 1 node0");
        assert_node_rects(&graph, node1, rect(100.0, 0.0, 100.0, 100.0), rect(100.0, 0.0, 100.0, 100.0), "case 1 node1");
        assert_node_rects(&graph, node2, rect(0.0, 0.0, 200.0, 100.0), rect(0.0, 0.0, 50.0, 100.0), "case 1 node2");
    }
    {
        let final_rect = rect(0.0, 0.0, 200.0, 100.0);
        graph.node_mut(node2).set_align_left_with_panel_constraint(false);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 2 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 2 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 200.0, 100.0), rect(0.0, 0.0, 100.0, 100.0), "case 2 node0");
        assert_node_rects(&graph, node1, rect(100.0, 0.0, 100.0, 100.0), rect(100.0, 0.0, 100.0, 100.0), "case 2 node1");
        assert_node_rects(&graph, node2, rect(100.0, 0.0, 100.0, 100.0), rect(100.0, 0.0, 50.0, 100.0), "case 2 node2");
    }
    {
        let final_rect = rect(0.0, 0.0, 200.0, 100.0);
        graph.node_mut(node2).set_align_left_with_constraint(None);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 3 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 3 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 200.0, 100.0), rect(0.0, 0.0, 100.0, 100.0), "case 3 node0");
        assert_node_rects(&graph, node1, rect(100.0, 0.0, 100.0, 100.0), rect(100.0, 0.0, 100.0, 100.0), "case 3 node1");
        assert_node_rects(&graph, node2, rect(100.0, 0.0, 100.0, 100.0), rect(125.0, 0.0, 50.0, 100.0), "case 3 node2");
    }
    {
        let final_rect = rect(0.0, 0.0, 250.0, 100.0);
        graph.node_mut(node2).set_align_horizontal_center_with_constraint(None);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 4 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 4 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 250.0, 100.0), rect(0.0, 0.0, 100.0, 100.0), "case 4 node0");
        assert_node_rects(&graph, node1, rect(100.0, 0.0, 150.0, 100.0), rect(100.0, 0.0, 100.0, 100.0), "case 4 node1");
        assert_node_rects(&graph, node2, rect(200.0, 0.0, 50.0, 100.0), rect(200.0, 0.0, 50.0, 100.0), "case 4 node2");
    }
    {
        let final_rect = rect(0.0, 0.0, 200.0, 100.0);
        graph.node_mut(node2).set_right_of_constraint(None);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 5 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 5 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 200.0, 100.0), rect(0.0, 0.0, 100.0, 100.0), "case 5 node0");
        assert_node_rects(&graph, node1, rect(100.0, 0.0, 100.0, 100.0), rect(100.0, 0.0, 100.0, 100.0), "case 5 node1");
        assert_node_rects(&graph, node2, rect(0.0, 0.0, 200.0, 100.0), rect(75.0, 0.0, 50.0, 100.0), "case 5 node2");
    }
}

/// `RelativePanelUnitTests.VerifyLeftwardPrecedence` (RelativePanelUnitTests.cs:539-682).
#[test]
fn verify_leftward_precedence() {
    let available = size(2000.0, 2000.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node2 = add_node_to_graph(&mut graph, 50.0, 100.0);

    graph.node_mut(node0).set_align_right_with_panel_constraint(true);
    graph.node_mut(node1).set_left_of_constraint(Some(node0));
    graph.node_mut(node2).set_align_horizontal_center_with_panel_constraint(true);
    graph.node_mut(node2).set_left_of_constraint(Some(node1));
    graph.node_mut(node2).set_align_horizontal_center_with_constraint(Some(node1));
    graph.node_mut(node2).set_align_right_with_constraint(Some(node1));
    graph.node_mut(node2).set_align_right_with_panel_constraint(true);

    {
        let final_rect = rect(0.0, 0.0, 200.0, 100.0);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 1 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 1 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 200.0, 100.0), rect(100.0, 0.0, 100.0, 100.0), "case 1 node0");
        assert_node_rects(&graph, node1, rect(0.0, 0.0, 100.0, 100.0), rect(0.0, 0.0, 100.0, 100.0), "case 1 node1");
        assert_node_rects(&graph, node2, rect(0.0, 0.0, 200.0, 100.0), rect(150.0, 0.0, 50.0, 100.0), "case 1 node2");
    }
    {
        let final_rect = rect(0.0, 0.0, 200.0, 100.0);
        graph.node_mut(node2).set_align_right_with_panel_constraint(false);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 2 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 2 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 200.0, 100.0), rect(100.0, 0.0, 100.0, 100.0), "case 2 node0");
        assert_node_rects(&graph, node1, rect(0.0, 0.0, 100.0, 100.0), rect(0.0, 0.0, 100.0, 100.0), "case 2 node1");
        assert_node_rects(&graph, node2, rect(0.0, 0.0, 100.0, 100.0), rect(50.0, 0.0, 50.0, 100.0), "case 2 node2");
    }
    {
        let final_rect = rect(0.0, 0.0, 200.0, 100.0);
        graph.node_mut(node2).set_align_right_with_constraint(None);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 3 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 3 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 200.0, 100.0), rect(100.0, 0.0, 100.0, 100.0), "case 3 node0");
        assert_node_rects(&graph, node1, rect(0.0, 0.0, 100.0, 100.0), rect(0.0, 0.0, 100.0, 100.0), "case 3 node1");
        assert_node_rects(&graph, node2, rect(0.0, 0.0, 100.0, 100.0), rect(25.0, 0.0, 50.0, 100.0), "case 3 node2");
    }
    {
        let final_rect = rect(0.0, 0.0, 250.0, 100.0);
        graph.node_mut(node2).set_align_horizontal_center_with_constraint(None);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 4 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 4 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 250.0, 100.0), rect(150.0, 0.0, 100.0, 100.0), "case 4 node0");
        assert_node_rects(&graph, node1, rect(0.0, 0.0, 150.0, 100.0), rect(50.0, 0.0, 100.0, 100.0), "case 4 node1");
        assert_node_rects(&graph, node2, rect(0.0, 0.0, 50.0, 100.0), rect(0.0, 0.0, 50.0, 100.0), "case 4 node2");
    }
    {
        let final_rect = rect(0.0, 0.0, 200.0, 100.0);
        graph.node_mut(node2).set_left_of_constraint(None);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 5 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 5 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 200.0, 100.0), rect(100.0, 0.0, 100.0, 100.0), "case 5 node0");
        assert_node_rects(&graph, node1, rect(0.0, 0.0, 100.0, 100.0), rect(0.0, 0.0, 100.0, 100.0), "case 5 node1");
        assert_node_rects(&graph, node2, rect(0.0, 0.0, 200.0, 100.0), rect(75.0, 0.0, 50.0, 100.0), "case 5 node2");
    }
}

/// `RelativePanelUnitTests.VerifyVerticallyFloatingAndOverlapping` (RelativePanelUnitTests.cs:684-725).
#[test]
fn verify_vertically_floating_and_overlapping() {
    let available = size(2000.0, 2000.0);
    let final_rect = rect(0.0, 0.0, 100.0, 200.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 100.0, 200.0);
    let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node2 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node3 = add_node_to_graph(&mut graph, 100.0, 100.0);
    graph.node_mut(node1).set_align_top_with_panel_constraint(true);
    graph.node_mut(node2).set_align_bottom_with_panel_constraint(true);
    graph.node_mut(node3).set_align_vertical_center_with_panel_constraint(true);

    let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
    assert_eq!(panel_size.width, final_rect.width, "panel width");
    assert_eq!(panel_size.height, final_rect.height, "panel height");
    assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 200.0), rect(0.0, 0.0, 100.0, 200.0), "node0");
    assert_node_rects(&graph, node1, rect(0.0, 0.0, 100.0, 200.0), rect(0.0, 0.0, 100.0, 100.0), "node1");
    assert_node_rects(&graph, node2, rect(0.0, 0.0, 100.0, 200.0), rect(0.0, 100.0, 100.0, 100.0), "node2");
    assert_node_rects(&graph, node3, rect(0.0, 0.0, 100.0, 200.0), rect(0.0, 50.0, 100.0, 100.0), "node3");
}

/// `RelativePanelUnitTests.VerifyHorizontallyFloatingAndOverlapping` (RelativePanelUnitTests.cs:727-768).
#[test]
fn verify_horizontally_floating_and_overlapping() {
    let available = size(2000.0, 2000.0);
    let final_rect = rect(0.0, 0.0, 200.0, 100.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 200.0, 100.0);
    let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node2 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node3 = add_node_to_graph(&mut graph, 100.0, 100.0);
    graph.node_mut(node1).set_align_left_with_panel_constraint(true);
    graph.node_mut(node2).set_align_right_with_panel_constraint(true);
    graph.node_mut(node3).set_align_horizontal_center_with_panel_constraint(true);

    let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
    assert_eq!(panel_size.width, final_rect.width, "panel width");
    assert_eq!(panel_size.height, final_rect.height, "panel height");
    assert_node_rects(&graph, node0, rect(0.0, 0.0, 200.0, 100.0), rect(0.0, 0.0, 200.0, 100.0), "node0");
    assert_node_rects(&graph, node1, rect(0.0, 0.0, 200.0, 100.0), rect(0.0, 0.0, 100.0, 100.0), "node1");
    assert_node_rects(&graph, node2, rect(0.0, 0.0, 200.0, 100.0), rect(100.0, 0.0, 100.0, 100.0), "node2");
    assert_node_rects(&graph, node3, rect(0.0, 0.0, 200.0, 100.0), rect(50.0, 0.0, 100.0, 100.0), "node3");
}

/// `RelativePanelUnitTests.VerifyAboveAndOutOfPanel` (RelativePanelUnitTests.cs:770-800).
#[test]
fn verify_above_and_out_of_panel() {
    let available = size(f32::INFINITY, f32::INFINITY);
    let final_rect = rect(0.0, 0.0, 100.0, 100.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
    graph.node_mut(node0).set_align_top_with_panel_constraint(true);
    graph.node_mut(node1).set_above_constraint(Some(node0));

    let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
    assert_eq!(panel_size.width, final_rect.width, "panel width");
    assert_eq!(panel_size.height, final_rect.height, "panel height");
    assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 100.0), rect(0.0, 0.0, 100.0, 100.0), "node0");
    assert_node_rects(&graph, node1, rect(0.0, 0.0, 100.0, 0.0), rect(0.0, 0.0, 100.0, 0.0), "node1");
}

/// `RelativePanelUnitTests.VerifyBelowAndOutOfPanel` (RelativePanelUnitTests.cs:802-832).
#[test]
fn verify_below_and_out_of_panel() {
    let available = size(f32::INFINITY, f32::INFINITY);
    let final_rect = rect(0.0, 0.0, 100.0, 100.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
    graph.node_mut(node0).set_align_bottom_with_panel_constraint(true);
    graph.node_mut(node1).set_below_constraint(Some(node0));

    let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
    assert_eq!(panel_size.width, final_rect.width, "panel width");
    assert_eq!(panel_size.height, final_rect.height, "panel height");
    assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 100.0), rect(0.0, 0.0, 100.0, 100.0), "node0");
    assert_node_rects(&graph, node1, rect(0.0, 100.0, 100.0, 0.0), rect(0.0, 100.0, 100.0, 0.0), "node1");
}

/// `RelativePanelUnitTests.VerifyLeftAndOutOfPanel` (RelativePanelUnitTests.cs:834-864).
#[test]
fn verify_left_and_out_of_panel() {
    let available = size(f32::INFINITY, f32::INFINITY);
    let final_rect = rect(0.0, 0.0, 100.0, 100.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
    graph.node_mut(node0).set_align_left_with_panel_constraint(true);
    graph.node_mut(node1).set_left_of_constraint(Some(node0));

    let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
    assert_eq!(panel_size.width, final_rect.width, "panel width");
    assert_eq!(panel_size.height, final_rect.height, "panel height");
    assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 100.0), rect(0.0, 0.0, 100.0, 100.0), "node0");
    assert_node_rects(&graph, node1, rect(0.0, 0.0, 0.0, 100.0), rect(0.0, 0.0, 0.0, 100.0), "node1");
}

/// `RelativePanelUnitTests.VerifyRightAndOutOfPanel` (RelativePanelUnitTests.cs:866-896).
#[test]
fn verify_right_and_out_of_panel() {
    let available = size(f32::INFINITY, f32::INFINITY);
    let final_rect = rect(0.0, 0.0, 100.0, 100.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
    graph.node_mut(node0).set_align_right_with_panel_constraint(true);
    graph.node_mut(node1).set_right_of_constraint(Some(node0));

    let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
    assert_eq!(panel_size.width, final_rect.width, "panel width");
    assert_eq!(panel_size.height, final_rect.height, "panel height");
    assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 100.0), rect(0.0, 0.0, 100.0, 100.0), "node0");
    assert_node_rects(&graph, node1, rect(100.0, 0.0, 0.0, 100.0), rect(100.0, 0.0, 0.0, 100.0), "node1");
}

fn vertical_multi_directional_leaf_case(final_h: f32) -> RPGraph {
    let available = size(2000.0, 2000.0);
    let final_rect = rect(0.0, 0.0, 100.0, final_h);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node1 = add_node_to_graph(&mut graph, 100.0, 200.0);
    let node2 = add_node_to_graph(&mut graph, 100.0, final_h - 300.0);
    graph.node_mut(node0).set_align_top_with_panel_constraint(true);
    graph.node_mut(node1).set_align_bottom_with_panel_constraint(true);
    graph.node_mut(node2).set_below_constraint(Some(node0));
    graph.node_mut(node2).set_above_constraint(Some(node1));

    let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
    assert_eq!(panel_size.width, final_rect.width, "panel width");
    assert_eq!(panel_size.height, final_rect.height, "panel height");
    assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, final_h), rect(0.0, 0.0, 100.0, 100.0), "node0");
    assert_node_rects(&graph, node1, rect(0.0, 0.0, 100.0, final_h), rect(0.0, final_h - 200.0, 100.0, 200.0), "node1");
    assert_node_rects(&graph, node2, rect(0.0, 100.0, 100.0, final_h - 300.0), rect(0.0, 100.0, 100.0, final_h - 300.0), "node2");
    graph
}

/// `RelativePanelUnitTests.VerifyVerticalMultiDirectionalLeaf` (RelativePanelUnitTests.cs:898-1010).
#[test]
fn verify_vertical_multi_directional_leaf() {
    for (index, final_h) in [550.0_f32, 450.0, 350.0].into_iter().enumerate() {
        let graph = vertical_multi_directional_leaf_case(final_h);
        assert_eq!(
            graph.node(2).arrange_rect.height,
            final_h - 300.0,
            "case {} node2 arrange height",
            index + 1
        );
    }
}

fn horizontal_multi_directional_leaf_case(final_w: f32) -> RPGraph {
    let available = size(2000.0, 2000.0);
    let final_rect = rect(0.0, 0.0, final_w, 100.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node1 = add_node_to_graph(&mut graph, 200.0, 100.0);
    let node2 = add_node_to_graph(&mut graph, final_w - 300.0, 100.0);
    graph.node_mut(node0).set_align_left_with_panel_constraint(true);
    graph.node_mut(node1).set_align_right_with_panel_constraint(true);
    graph.node_mut(node2).set_right_of_constraint(Some(node0));
    graph.node_mut(node2).set_left_of_constraint(Some(node1));

    let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
    assert_eq!(panel_size.width, final_rect.width, "panel width");
    assert_eq!(panel_size.height, final_rect.height, "panel height");
    assert_node_rects(&graph, node0, rect(0.0, 0.0, final_w, 100.0), rect(0.0, 0.0, 100.0, 100.0), "node0");
    assert_node_rects(&graph, node1, rect(0.0, 0.0, final_w, 100.0), rect(final_w - 200.0, 0.0, 200.0, 100.0), "node1");
    assert_node_rects(&graph, node2, rect(100.0, 0.0, final_w - 300.0, 100.0), rect(100.0, 0.0, final_w - 300.0, 100.0), "node2");
    graph
}

/// `RelativePanelUnitTests.VerifyHorizontalMultiDirectionalLeaf` (RelativePanelUnitTests.cs:1012-1124).
#[test]
fn verify_horizontal_multi_directional_leaf() {
    for (index, final_w) in [550.0_f32, 450.0, 350.0].into_iter().enumerate() {
        let graph = horizontal_multi_directional_leaf_case(final_w);
        assert_eq!(
            graph.node(2).arrange_rect.width,
            final_w - 300.0,
            "case {} node2 arrange width",
            index + 1
        );
    }
}

/// `RelativePanelUnitTests.VerifyAboveVerticallyCenteredRoot` (RelativePanelUnitTests.cs:1126-1181).
#[test]
fn verify_above_vertically_centered_root() {
    let available = size(2000.0, 2000.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node1 = add_node_to_graph(&mut graph, 100.0, 200.0);
    graph.node_mut(node0).set_align_vertical_center_with_panel_constraint(true);
    graph.node_mut(node1).set_align_bottom_with_constraint(Some(node0));
    graph.measure_nodes(available).expect("measure nodes");

    {
        let final_rect = rect(0.0, 0.0, 100.0, 300.0);
        let panel_size = graph.calculate_desired_size();
        graph.arrange_nodes(final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 1 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 1 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 300.0), rect(0.0, 100.0, 100.0, 100.0), "case 1 node0");
        assert_node_rects(&graph, node1, rect(0.0, 0.0, 100.0, 200.0), rect(0.0, 0.0, 100.0, 200.0), "case 1 node1");
    }
    {
        let final_rect = rect(0.0, 0.0, 100.0, 500.0);
        graph.node_mut(node1).set_align_bottom_with_constraint(None);
        graph.node_mut(node1).set_above_constraint(Some(node0));
        let panel_size = graph.calculate_desired_size();
        graph.arrange_nodes(final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 2 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 2 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 500.0), rect(0.0, 200.0, 100.0, 100.0), "case 2 node0");
        assert_node_rects(&graph, node1, rect(0.0, 0.0, 100.0, 200.0), rect(0.0, 0.0, 100.0, 200.0), "case 2 node1");
    }
}

/// `RelativePanelUnitTests.VerifyBelowVerticallyCenteredRoot` (RelativePanelUnitTests.cs:1183-1238).
#[test]
fn verify_below_vertically_centered_root() {
    let available = size(2000.0, 2000.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node1 = add_node_to_graph(&mut graph, 100.0, 200.0);
    graph.node_mut(node0).set_align_vertical_center_with_panel_constraint(true);
    graph.node_mut(node1).set_align_top_with_constraint(Some(node0));
    graph.measure_nodes(available).expect("measure nodes");

    {
        let final_rect = rect(0.0, 0.0, 100.0, 300.0);
        let panel_size = graph.calculate_desired_size();
        graph.arrange_nodes(final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 1 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 1 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 300.0), rect(0.0, 100.0, 100.0, 100.0), "case 1 node0");
        assert_node_rects(&graph, node1, rect(0.0, 100.0, 100.0, 200.0), rect(0.0, 100.0, 100.0, 200.0), "case 1 node1");
    }
    {
        let final_rect = rect(0.0, 0.0, 100.0, 500.0);
        graph.node_mut(node1).set_align_top_with_constraint(None);
        graph.node_mut(node1).set_below_constraint(Some(node0));
        let panel_size = graph.calculate_desired_size();
        graph.arrange_nodes(final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 2 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 2 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 100.0, 500.0), rect(0.0, 200.0, 100.0, 100.0), "case 2 node0");
        assert_node_rects(&graph, node1, rect(0.0, 300.0, 100.0, 200.0), rect(0.0, 300.0, 100.0, 200.0), "case 2 node1");
    }
}

/// `RelativePanelUnitTests.VerifyLeftOfHorizontallyCenteredRoot` (RelativePanelUnitTests.cs:1240-1295).
#[test]
fn verify_left_of_horizontally_centered_root() {
    let available = size(2000.0, 2000.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node1 = add_node_to_graph(&mut graph, 200.0, 100.0);
    graph.node_mut(node0).set_align_horizontal_center_with_panel_constraint(true);
    graph.node_mut(node1).set_align_right_with_constraint(Some(node0));
    graph.measure_nodes(available).expect("measure nodes");

    {
        let final_rect = rect(0.0, 0.0, 300.0, 100.0);
        let panel_size = graph.calculate_desired_size();
        graph.arrange_nodes(final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 1 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 1 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 300.0, 100.0), rect(100.0, 0.0, 100.0, 100.0), "case 1 node0");
        assert_node_rects(&graph, node1, rect(0.0, 0.0, 200.0, 100.0), rect(0.0, 0.0, 200.0, 100.0), "case 1 node1");
    }
    {
        let final_rect = rect(0.0, 0.0, 500.0, 100.0);
        graph.node_mut(node1).set_align_right_with_constraint(None);
        graph.node_mut(node1).set_left_of_constraint(Some(node0));
        let panel_size = graph.calculate_desired_size();
        graph.arrange_nodes(final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 2 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 2 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 500.0, 100.0), rect(200.0, 0.0, 100.0, 100.0), "case 2 node0");
        assert_node_rects(&graph, node1, rect(0.0, 0.0, 200.0, 100.0), rect(0.0, 0.0, 200.0, 100.0), "case 2 node1");
    }
}

/// `RelativePanelUnitTests.VerifyRightOfHorizontallyCenteredRoot` (RelativePanelUnitTests.cs:1297-1352).
#[test]
fn verify_right_of_horizontally_centered_root() {
    let available = size(2000.0, 2000.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node1 = add_node_to_graph(&mut graph, 200.0, 100.0);
    graph.node_mut(node0).set_align_horizontal_center_with_panel_constraint(true);
    graph.node_mut(node1).set_align_left_with_constraint(Some(node0));
    graph.measure_nodes(available).expect("measure nodes");

    {
        let final_rect = rect(0.0, 0.0, 300.0, 100.0);
        let panel_size = graph.calculate_desired_size();
        graph.arrange_nodes(final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 1 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 1 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 300.0, 100.0), rect(100.0, 0.0, 100.0, 100.0), "case 1 node0");
        assert_node_rects(&graph, node1, rect(100.0, 0.0, 200.0, 100.0), rect(100.0, 0.0, 200.0, 100.0), "case 1 node1");
    }
    {
        let final_rect = rect(0.0, 0.0, 500.0, 100.0);
        graph.node_mut(node1).set_align_left_with_constraint(None);
        graph.node_mut(node1).set_right_of_constraint(Some(node0));
        let panel_size = graph.calculate_desired_size();
        graph.arrange_nodes(final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 2 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 2 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 500.0, 100.0), rect(200.0, 0.0, 100.0, 100.0), "case 2 node0");
        assert_node_rects(&graph, node1, rect(300.0, 0.0, 200.0, 100.0), rect(300.0, 0.0, 200.0, 100.0), "case 2 node1");
    }
}

/// `RelativePanelUnitTests.VerifyVerticallyCenteredChains` (RelativePanelUnitTests.cs:1354-1429).
#[test]
fn verify_vertically_centered_chains() {
    let available = size(2000.0, 2000.0);
    {
        let final_rect = rect(0.0, 0.0, 200.0, 300.0);
        let mut graph = RPGraph::new();
        let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node2 = add_node_to_graph(&mut graph, 100.0, 300.0);
        graph.node_mut(node0).set_align_vertical_center_with_panel_constraint(true);
        graph.node_mut(node1).set_above_constraint(Some(node0));
        graph.node_mut(node2).set_align_top_with_constraint(Some(node1));
        graph.node_mut(node2).set_right_of_constraint(Some(node1));

        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 1 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 1 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 200.0, 300.0), rect(0.0, 100.0, 100.0, 100.0), "case 1 node0");
        assert_node_rects(&graph, node1, rect(0.0, 0.0, 200.0, 100.0), rect(0.0, 0.0, 100.0, 100.0), "case 1 node1");
        assert_node_rects(&graph, node2, rect(100.0, 0.0, 100.0, 300.0), rect(100.0, 0.0, 100.0, 300.0), "case 1 node2");
    }
    {
        let final_rect = rect(0.0, 0.0, 200.0, 300.0);
        let mut graph = RPGraph::new();
        let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node2 = add_node_to_graph(&mut graph, 100.0, 300.0);
        graph.node_mut(node0).set_align_vertical_center_with_panel_constraint(true);
        graph.node_mut(node1).set_below_constraint(Some(node0));
        graph.node_mut(node2).set_align_bottom_with_constraint(Some(node1));
        graph.node_mut(node2).set_right_of_constraint(Some(node1));

        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 2 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 2 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 200.0, 300.0), rect(0.0, 100.0, 100.0, 100.0), "case 2 node0");
        assert_node_rects(&graph, node1, rect(0.0, 200.0, 200.0, 100.0), rect(0.0, 200.0, 100.0, 100.0), "case 2 node1");
        assert_node_rects(&graph, node2, rect(100.0, 0.0, 100.0, 300.0), rect(100.0, 0.0, 100.0, 300.0), "case 2 node2");
    }
}

/// `RelativePanelUnitTests.VerifyHorizontallyCenteredChains` (RelativePanelUnitTests.cs:1431-1506).
#[test]
fn verify_horizontally_centered_chains() {
    let available = size(2000.0, 2000.0);
    {
        let final_rect = rect(0.0, 0.0, 300.0, 200.0);
        let mut graph = RPGraph::new();
        let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node2 = add_node_to_graph(&mut graph, 300.0, 100.0);
        graph.node_mut(node0).set_align_horizontal_center_with_panel_constraint(true);
        graph.node_mut(node1).set_left_of_constraint(Some(node0));
        graph.node_mut(node2).set_align_left_with_constraint(Some(node1));
        graph.node_mut(node2).set_below_constraint(Some(node1));

        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 1 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 1 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 300.0, 200.0), rect(100.0, 0.0, 100.0, 100.0), "case 1 node0");
        assert_node_rects(&graph, node1, rect(0.0, 0.0, 100.0, 200.0), rect(0.0, 0.0, 100.0, 100.0), "case 1 node1");
        assert_node_rects(&graph, node2, rect(0.0, 100.0, 300.0, 100.0), rect(0.0, 100.0, 300.0, 100.0), "case 1 node2");
    }
    {
        let final_rect = rect(0.0, 0.0, 300.0, 200.0);
        let mut graph = RPGraph::new();
        let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node2 = add_node_to_graph(&mut graph, 300.0, 100.0);
        graph.node_mut(node0).set_align_horizontal_center_with_panel_constraint(true);
        graph.node_mut(node1).set_right_of_constraint(Some(node0));
        graph.node_mut(node2).set_align_right_with_constraint(Some(node1));
        graph.node_mut(node2).set_below_constraint(Some(node1));

        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 2 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 2 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 300.0, 200.0), rect(100.0, 0.0, 100.0, 100.0), "case 2 node0");
        assert_node_rects(&graph, node1, rect(200.0, 0.0, 100.0, 200.0), rect(200.0, 0.0, 100.0, 100.0), "case 2 node1");
        assert_node_rects(&graph, node2, rect(0.0, 100.0, 300.0, 100.0), rect(0.0, 100.0, 300.0, 100.0), "case 2 node2");
    }
}

/// `RelativePanelUnitTests.VerifySimultaneousTopAndBottomAlignment` (RelativePanelUnitTests.cs:1508-1650).
#[test]
fn verify_simultaneous_top_and_bottom_alignment() {
    let available = size(2000.0, 2000.0);
    {
        let final_rect = rect(0.0, 0.0, 200.0, 400.0);
        let mut graph = RPGraph::new();
        let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node1 = add_node_to_graph(&mut graph, 100.0, 200.0);
        let node2 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node3 = add_node_to_graph(&mut graph, 100.0, 100.0);
        graph.node_mut(node0).set_align_top_with_panel_constraint(true);
        graph.node_mut(node1).set_below_constraint(Some(node0));
        graph.node_mut(node2).set_right_of_constraint(Some(node1));
        graph.node_mut(node2).set_align_top_with_constraint(Some(node1));
        graph.node_mut(node2).set_align_bottom_with_constraint(Some(node1));
        graph.node_mut(node3).set_below_constraint(Some(node2));
        graph.node_mut(node3).set_align_left_with_constraint(Some(node2));

        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 1 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 1 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 200.0, 400.0), rect(0.0, 0.0, 100.0, 100.0), "case 1 node0");
        assert_node_rects(&graph, node1, rect(0.0, 100.0, 200.0, 300.0), rect(0.0, 100.0, 100.0, 200.0), "case 1 node1");
        assert_node_rects(&graph, node2, rect(100.0, 100.0, 100.0, 200.0), rect(100.0, 100.0, 100.0, 200.0), "case 1 node2");
        assert_node_rects(&graph, node3, rect(100.0, 300.0, 100.0, 100.0), rect(100.0, 300.0, 100.0, 100.0), "case 1 node3");
    }
    {
        let final_rect = rect(0.0, 0.0, 200.0, 400.0);
        let mut graph = RPGraph::new();
        let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node1 = add_node_to_graph(&mut graph, 100.0, 200.0);
        let node2 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node3 = add_node_to_graph(&mut graph, 100.0, 100.0);
        graph.node_mut(node0).set_align_bottom_with_panel_constraint(true);
        graph.node_mut(node1).set_above_constraint(Some(node0));
        graph.node_mut(node2).set_right_of_constraint(Some(node1));
        graph.node_mut(node2).set_align_top_with_constraint(Some(node1));
        graph.node_mut(node2).set_align_bottom_with_constraint(Some(node1));
        graph.node_mut(node3).set_above_constraint(Some(node2));
        graph.node_mut(node3).set_align_left_with_constraint(Some(node2));

        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 2 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 2 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 200.0, 400.0), rect(0.0, 300.0, 100.0, 100.0), "case 2 node0");
        assert_node_rects(&graph, node1, rect(0.0, 0.0, 200.0, 300.0), rect(0.0, 100.0, 100.0, 200.0), "case 2 node1");
        assert_node_rects(&graph, node2, rect(100.0, 100.0, 100.0, 200.0), rect(100.0, 100.0, 100.0, 200.0), "case 2 node2");
        assert_node_rects(&graph, node3, rect(100.0, 0.0, 100.0, 100.0), rect(100.0, 0.0, 100.0, 100.0), "case 2 node3");
    }
    {
        let final_rect = rect(0.0, 0.0, 200.0, 400.0);
        let mut graph = RPGraph::new();
        let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node2 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node3 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node4 = add_node_to_graph(&mut graph, 100.0, 100.0);
        graph.node_mut(node0).set_align_top_with_panel_constraint(true);
        graph.node_mut(node1).set_below_constraint(Some(node0));
        graph.node_mut(node2).set_below_constraint(Some(node1));
        graph.node_mut(node3).set_right_of_constraint(Some(node1));
        graph.node_mut(node3).set_align_top_with_constraint(Some(node1));
        graph.node_mut(node3).set_align_bottom_with_constraint(Some(node2));
        graph.node_mut(node4).set_below_constraint(Some(node3));
        graph.node_mut(node4).set_align_left_with_constraint(Some(node3));

        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 3 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 3 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 200.0, 400.0), rect(0.0, 0.0, 100.0, 100.0), "case 3 node0");
        assert_node_rects(&graph, node1, rect(0.0, 100.0, 200.0, 300.0), rect(0.0, 100.0, 100.0, 100.0), "case 3 node1");
        assert_node_rects(&graph, node2, rect(0.0, 200.0, 200.0, 200.0), rect(0.0, 200.0, 100.0, 100.0), "case 3 node2");
        assert_node_rects(&graph, node3, rect(100.0, 100.0, 100.0, 200.0), rect(100.0, 100.0, 100.0, 200.0), "case 3 node3");
        assert_node_rects(&graph, node4, rect(100.0, 300.0, 100.0, 100.0), rect(100.0, 300.0, 100.0, 100.0), "case 3 node4");
    }
}

/// `RelativePanelUnitTests.VerifySimultaneousLeftAndRightAlignment` (RelativePanelUnitTests.cs:1652-1793).
#[test]
fn verify_simultaneous_left_and_right_alignment() {
    let available = size(2000.0, 2000.0);
    {
        let final_rect = rect(0.0, 0.0, 400.0, 200.0);
        let mut graph = RPGraph::new();
        let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node1 = add_node_to_graph(&mut graph, 200.0, 100.0);
        let node2 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node3 = add_node_to_graph(&mut graph, 100.0, 100.0);
        graph.node_mut(node0).set_align_left_with_panel_constraint(true);
        graph.node_mut(node1).set_right_of_constraint(Some(node0));
        graph.node_mut(node2).set_below_constraint(Some(node1));
        graph.node_mut(node2).set_align_left_with_constraint(Some(node1));
        graph.node_mut(node2).set_align_right_with_constraint(Some(node1));
        graph.node_mut(node3).set_right_of_constraint(Some(node2));
        graph.node_mut(node3).set_align_top_with_constraint(Some(node2));

        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 1 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 1 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 400.0, 200.0), rect(0.0, 0.0, 100.0, 100.0), "case 1 node0");
        assert_node_rects(&graph, node1, rect(100.0, 0.0, 300.0, 200.0), rect(100.0, 0.0, 200.0, 100.0), "case 1 node1");
        assert_node_rects(&graph, node2, rect(100.0, 100.0, 200.0, 100.0), rect(100.0, 100.0, 200.0, 100.0), "case 1 node2");
        assert_node_rects(&graph, node3, rect(300.0, 100.0, 100.0, 100.0), rect(300.0, 100.0, 100.0, 100.0), "case 1 node3");
    }
    {
        let final_rect = rect(0.0, 0.0, 400.0, 200.0);
        let mut graph = RPGraph::new();
        let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node1 = add_node_to_graph(&mut graph, 200.0, 100.0);
        let node2 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node3 = add_node_to_graph(&mut graph, 100.0, 100.0);
        graph.node_mut(node0).set_align_right_with_panel_constraint(true);
        graph.node_mut(node1).set_left_of_constraint(Some(node0));
        graph.node_mut(node2).set_below_constraint(Some(node1));
        graph.node_mut(node2).set_align_left_with_constraint(Some(node1));
        graph.node_mut(node2).set_align_right_with_constraint(Some(node1));
        graph.node_mut(node3).set_left_of_constraint(Some(node2));
        graph.node_mut(node3).set_align_top_with_constraint(Some(node2));

        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 2 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 2 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 400.0, 200.0), rect(300.0, 0.0, 100.0, 100.0), "case 2 node0");
        assert_node_rects(&graph, node1, rect(0.0, 0.0, 300.0, 200.0), rect(100.0, 0.0, 200.0, 100.0), "case 2 node1");
        assert_node_rects(&graph, node2, rect(100.0, 100.0, 200.0, 100.0), rect(100.0, 100.0, 200.0, 100.0), "case 2 node2");
        assert_node_rects(&graph, node3, rect(0.0, 100.0, 100.0, 100.0), rect(0.0, 100.0, 100.0, 100.0), "case 2 node3");
    }
    {
        let final_rect = rect(0.0, 0.0, 400.0, 200.0);
        let mut graph = RPGraph::new();
        let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node2 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node3 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node4 = add_node_to_graph(&mut graph, 100.0, 100.0);
        graph.node_mut(node0).set_align_left_with_panel_constraint(true);
        graph.node_mut(node1).set_right_of_constraint(Some(node0));
        graph.node_mut(node2).set_right_of_constraint(Some(node1));
        graph.node_mut(node3).set_below_constraint(Some(node1));
        graph.node_mut(node3).set_align_left_with_constraint(Some(node1));
        graph.node_mut(node3).set_align_right_with_constraint(Some(node2));
        graph.node_mut(node4).set_right_of_constraint(Some(node3));
        graph.node_mut(node4).set_align_top_with_constraint(Some(node3));

        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 3 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 3 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 400.0, 200.0), rect(0.0, 0.0, 100.0, 100.0), "case 3 node0");
        assert_node_rects(&graph, node1, rect(100.0, 0.0, 300.0, 200.0), rect(100.0, 0.0, 100.0, 100.0), "case 3 node1");
        assert_node_rects(&graph, node2, rect(200.0, 0.0, 200.0, 200.0), rect(200.0, 0.0, 100.0, 100.0), "case 3 node2");
        assert_node_rects(&graph, node3, rect(100.0, 100.0, 200.0, 100.0), rect(100.0, 100.0, 200.0, 100.0), "case 3 node3");
        assert_node_rects(&graph, node4, rect(300.0, 100.0, 100.0, 100.0), rect(300.0, 100.0, 100.0, 100.0), "case 3 node4");
    }
}

/// `RelativePanelUnitTests.VerifySimultaneousTopAndBottomAlignmentToChains` (RelativePanelUnitTests.cs:1795-1920).
#[test]
fn verify_simultaneous_top_and_bottom_alignment_to_chains() {
    let available = size(2000.0, 2000.0);
    {
        let final_rect = rect(0.0, 0.0, 300.0, 600.0);
        let mut graph = RPGraph::new();
        let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node2 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node3 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node4 = add_node_to_graph(&mut graph, 100.0, 200.0);
        let node5 = add_node_to_graph(&mut graph, 100.0, 200.0);
        let node6 = add_node_to_graph(&mut graph, 100.0, 400.0);
        graph.node_mut(node0).set_align_top_with_panel_constraint(true);
        graph.node_mut(node1).set_below_constraint(Some(node0));
        graph.node_mut(node2).set_align_bottom_with_panel_constraint(true);
        graph.node_mut(node3).set_above_constraint(Some(node2));
        graph.node_mut(node4).set_align_top_with_constraint(Some(node1));
        graph.node_mut(node4).set_right_of_constraint(Some(node1));
        graph.node_mut(node4).set_above_constraint(Some(node5));
        graph.node_mut(node5).set_right_of_constraint(Some(node3));
        graph.node_mut(node5).set_align_bottom_with_constraint(Some(node3));
        graph.node_mut(node6).set_align_top_with_constraint(Some(node4));
        graph.node_mut(node6).set_align_bottom_with_constraint(Some(node5));
        graph.node_mut(node6).set_right_of_constraint(Some(node4));

        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 1 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 1 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 300.0, 600.0), rect(0.0, 0.0, 100.0, 100.0), "case 1 node0");
        assert_node_rects(&graph, node1, rect(0.0, 100.0, 300.0, 500.0), rect(0.0, 100.0, 100.0, 100.0), "case 1 node1");
        assert_node_rects(&graph, node2, rect(0.0, 0.0, 300.0, 600.0), rect(0.0, 500.0, 100.0, 100.0), "case 1 node2");
        assert_node_rects(&graph, node3, rect(0.0, 0.0, 300.0, 500.0), rect(0.0, 400.0, 100.0, 100.0), "case 1 node3");
        assert_node_rects(&graph, node4, rect(100.0, 100.0, 200.0, 200.0), rect(100.0, 100.0, 100.0, 200.0), "case 1 node4");
        assert_node_rects(&graph, node5, rect(100.0, 0.0, 200.0, 500.0), rect(100.0, 300.0, 100.0, 200.0), "case 1 node5");
        assert_node_rects(&graph, node6, rect(200.0, 100.0, 100.0, 400.0), rect(200.0, 100.0, 100.0, 400.0), "case 1 node6");
    }
    {
        let final_rect = rect(0.0, 0.0, 300.0, 600.0);
        let mut graph = RPGraph::new();
        let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node2 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node3 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node4 = add_node_to_graph(&mut graph, 100.0, 400.0);
        let node5 = add_node_to_graph(&mut graph, 100.0, 400.0);
        graph.node_mut(node0).set_align_top_with_panel_constraint(true);
        graph.node_mut(node1).set_below_constraint(Some(node0));
        graph.node_mut(node2).set_align_bottom_with_panel_constraint(true);
        graph.node_mut(node3).set_above_constraint(Some(node2));
        graph.node_mut(node4).set_align_top_with_constraint(Some(node1));
        graph.node_mut(node4).set_align_bottom_with_constraint(Some(node3));
        graph.node_mut(node4).set_right_of_constraint(Some(node1));
        graph.node_mut(node5).set_align_top_with_constraint(Some(node4));
        graph.node_mut(node5).set_align_bottom_with_constraint(Some(node4));
        graph.node_mut(node5).set_right_of_constraint(Some(node4));

        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 2 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 2 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 300.0, 600.0), rect(0.0, 0.0, 100.0, 100.0), "case 2 node0");
        assert_node_rects(&graph, node1, rect(0.0, 100.0, 300.0, 500.0), rect(0.0, 100.0, 100.0, 100.0), "case 2 node1");
        assert_node_rects(&graph, node2, rect(0.0, 0.0, 300.0, 600.0), rect(0.0, 500.0, 100.0, 100.0), "case 2 node2");
        assert_node_rects(&graph, node3, rect(0.0, 0.0, 300.0, 500.0), rect(0.0, 400.0, 100.0, 100.0), "case 2 node3");
        assert_node_rects(&graph, node4, rect(100.0, 100.0, 200.0, 400.0), rect(100.0, 100.0, 100.0, 400.0), "case 2 node4");
        assert_node_rects(&graph, node5, rect(200.0, 100.0, 100.0, 400.0), rect(200.0, 100.0, 100.0, 400.0), "case 2 node5");
    }
}

/// `RelativePanelUnitTests.VerifySimultaneousLeftAndRightAlignmentToChains` (RelativePanelUnitTests.cs:1922-2047).
#[test]
fn verify_simultaneous_left_and_right_alignment_to_chains() {
    let available = size(2000.0, 2000.0);
    {
        let final_rect = rect(0.0, 0.0, 600.0, 300.0);
        let mut graph = RPGraph::new();
        let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node2 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node3 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node4 = add_node_to_graph(&mut graph, 200.0, 100.0);
        let node5 = add_node_to_graph(&mut graph, 200.0, 100.0);
        let node6 = add_node_to_graph(&mut graph, 400.0, 100.0);
        graph.node_mut(node0).set_align_left_with_panel_constraint(true);
        graph.node_mut(node1).set_right_of_constraint(Some(node0));
        graph.node_mut(node2).set_align_right_with_panel_constraint(true);
        graph.node_mut(node3).set_left_of_constraint(Some(node2));
        graph.node_mut(node4).set_align_left_with_constraint(Some(node1));
        graph.node_mut(node4).set_below_constraint(Some(node1));
        graph.node_mut(node4).set_left_of_constraint(Some(node5));
        graph.node_mut(node5).set_below_constraint(Some(node3));
        graph.node_mut(node5).set_align_right_with_constraint(Some(node3));
        graph.node_mut(node6).set_align_left_with_constraint(Some(node4));
        graph.node_mut(node6).set_align_right_with_constraint(Some(node5));
        graph.node_mut(node6).set_below_constraint(Some(node4));

        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 1 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 1 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 600.0, 300.0), rect(0.0, 0.0, 100.0, 100.0), "case 1 node0");
        assert_node_rects(&graph, node1, rect(100.0, 0.0, 500.0, 300.0), rect(100.0, 0.0, 100.0, 100.0), "case 1 node1");
        assert_node_rects(&graph, node2, rect(0.0, 0.0, 600.0, 300.0), rect(500.0, 0.0, 100.0, 100.0), "case 1 node2");
        assert_node_rects(&graph, node3, rect(0.0, 0.0, 500.0, 300.0), rect(400.0, 0.0, 100.0, 100.0), "case 1 node3");
        assert_node_rects(&graph, node4, rect(100.0, 100.0, 200.0, 200.0), rect(100.0, 100.0, 200.0, 100.0), "case 1 node4");
        assert_node_rects(&graph, node5, rect(0.0, 100.0, 500.0, 200.0), rect(300.0, 100.0, 200.0, 100.0), "case 1 node5");
        assert_node_rects(&graph, node6, rect(100.0, 200.0, 400.0, 100.0), rect(100.0, 200.0, 400.0, 100.0), "case 1 node6");
    }
    {
        let final_rect = rect(0.0, 0.0, 600.0, 300.0);
        let mut graph = RPGraph::new();
        let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node2 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node3 = add_node_to_graph(&mut graph, 100.0, 100.0);
        let node4 = add_node_to_graph(&mut graph, 400.0, 100.0);
        let node5 = add_node_to_graph(&mut graph, 400.0, 100.0);
        graph.node_mut(node0).set_align_left_with_panel_constraint(true);
        graph.node_mut(node1).set_right_of_constraint(Some(node0));
        graph.node_mut(node2).set_align_right_with_panel_constraint(true);
        graph.node_mut(node3).set_left_of_constraint(Some(node2));
        graph.node_mut(node4).set_align_left_with_constraint(Some(node1));
        graph.node_mut(node4).set_align_right_with_constraint(Some(node3));
        graph.node_mut(node4).set_below_constraint(Some(node1));
        graph.node_mut(node5).set_align_left_with_constraint(Some(node4));
        graph.node_mut(node5).set_align_right_with_constraint(Some(node4));
        graph.node_mut(node5).set_below_constraint(Some(node4));

        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 2 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 2 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 600.0, 300.0), rect(0.0, 0.0, 100.0, 100.0), "case 2 node0");
        assert_node_rects(&graph, node1, rect(100.0, 0.0, 500.0, 300.0), rect(100.0, 0.0, 100.0, 100.0), "case 2 node1");
        assert_node_rects(&graph, node2, rect(0.0, 0.0, 600.0, 300.0), rect(500.0, 0.0, 100.0, 100.0), "case 2 node2");
        assert_node_rects(&graph, node3, rect(0.0, 0.0, 500.0, 300.0), rect(400.0, 0.0, 100.0, 100.0), "case 2 node3");
        assert_node_rects(&graph, node4, rect(100.0, 100.0, 400.0, 200.0), rect(100.0, 100.0, 400.0, 100.0), "case 2 node4");
        assert_node_rects(&graph, node5, rect(100.0, 200.0, 400.0, 100.0), rect(100.0, 200.0, 400.0, 100.0), "case 2 node5");
    }
}

/// `RelativePanelUnitTests.VerifyChainWithHorizontallyCenteredSiblings` (RelativePanelUnitTests.cs:2049-2127).
#[test]
fn verify_chain_with_horizontally_centered_siblings() {
    let available = size(2000.0, 2000.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 200.0, 100.0);
    let node1 = add_node_to_graph(&mut graph, 200.0, 100.0);
    let node2 = add_node_to_graph(&mut graph, 300.0, 100.0);
    let node3 = add_node_to_graph(&mut graph, 100.0, 100.0);
    graph.node_mut(node0).set_align_top_with_panel_constraint(true);
    graph.node_mut(node0).set_align_left_with_panel_constraint(true);
    graph.node_mut(node1).set_right_of_constraint(Some(node0));
    graph.node_mut(node2).set_below_constraint(Some(node1));
    graph.node_mut(node2).set_align_horizontal_center_with_constraint(Some(node1));
    graph.node_mut(node3).set_left_of_constraint(Some(node2));
    graph.node_mut(node3).set_align_top_with_constraint(Some(node2));

    {
        let final_rect = rect(0.0, 0.0, 450.0, 200.0);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 1 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 1 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 450.0, 200.0), rect(0.0, 0.0, 200.0, 100.0), "case 1 node0");
        assert_node_rects(&graph, node1, rect(200.0, 0.0, 250.0, 200.0), rect(200.0, 0.0, 200.0, 100.0), "case 1 node1");
        assert_node_rects(&graph, node2, rect(150.0, 100.0, 300.0, 100.0), rect(150.0, 100.0, 300.0, 100.0), "case 1 node2");
        assert_node_rects(&graph, node3, rect(0.0, 100.0, 150.0, 100.0), rect(50.0, 100.0, 100.0, 100.0), "case 1 node3");
    }
    {
        let final_rect = rect(0.0, 0.0, 550.0, 200.0);
        graph.node_mut(node3).set_left_of_constraint(None);
        graph.node_mut(node3).set_right_of_constraint(Some(node2));
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 2 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 2 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 550.0, 200.0), rect(0.0, 0.0, 200.0, 100.0), "case 2 node0");
        assert_node_rects(&graph, node1, rect(200.0, 0.0, 350.0, 200.0), rect(200.0, 0.0, 200.0, 100.0), "case 2 node1");
        assert_node_rects(&graph, node2, rect(50.0, 100.0, 500.0, 100.0), rect(150.0, 100.0, 300.0, 100.0), "case 2 node2");
        assert_node_rects(&graph, node3, rect(450.0, 100.0, 100.0, 100.0), rect(450.0, 100.0, 100.0, 100.0), "case 2 node3");
    }
}

/// `RelativePanelUnitTests.VerifyChainWithVerticallyCenteredSiblings` (RelativePanelUnitTests.cs:2129-2207).
#[test]
fn verify_chain_with_vertically_centered_siblings() {
    let available = size(2000.0, 2000.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 100.0, 200.0);
    let node1 = add_node_to_graph(&mut graph, 100.0, 200.0);
    let node2 = add_node_to_graph(&mut graph, 100.0, 300.0);
    let node3 = add_node_to_graph(&mut graph, 100.0, 100.0);
    graph.node_mut(node0).set_align_top_with_panel_constraint(true);
    graph.node_mut(node0).set_align_left_with_panel_constraint(true);
    graph.node_mut(node1).set_below_constraint(Some(node0));
    graph.node_mut(node2).set_right_of_constraint(Some(node1));
    graph.node_mut(node2).set_align_vertical_center_with_constraint(Some(node1));
    graph.node_mut(node3).set_above_constraint(Some(node2));
    graph.node_mut(node3).set_align_left_with_constraint(Some(node2));

    {
        let final_rect = rect(0.0, 0.0, 200.0, 450.0);
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 1 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 1 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 200.0, 450.0), rect(0.0, 0.0, 100.0, 200.0), "case 1 node0");
        assert_node_rects(&graph, node1, rect(0.0, 200.0, 200.0, 250.0), rect(0.0, 200.0, 100.0, 200.0), "case 1 node1");
        assert_node_rects(&graph, node2, rect(100.0, 150.0, 100.0, 300.0), rect(100.0, 150.0, 100.0, 300.0), "case 1 node2");
        assert_node_rects(&graph, node3, rect(100.0, 0.0, 100.0, 150.0), rect(100.0, 50.0, 100.0, 100.0), "case 1 node3");
    }
    {
        let final_rect = rect(0.0, 0.0, 200.0, 550.0);
        graph.node_mut(node3).set_above_constraint(None);
        graph.node_mut(node3).set_below_constraint(Some(node2));
        let panel_size = measure_desired_arrange(&mut graph, available, final_rect);
        assert_eq!(panel_size.width, final_rect.width, "case 2 panel width");
        assert_eq!(panel_size.height, final_rect.height, "case 2 panel height");
        assert_node_rects(&graph, node0, rect(0.0, 0.0, 200.0, 550.0), rect(0.0, 0.0, 100.0, 200.0), "case 2 node0");
        assert_node_rects(&graph, node1, rect(0.0, 200.0, 200.0, 350.0), rect(0.0, 200.0, 100.0, 200.0), "case 2 node1");
        assert_node_rects(&graph, node2, rect(100.0, 50.0, 100.0, 500.0), rect(100.0, 150.0, 100.0, 300.0), "case 2 node2");
        assert_node_rects(&graph, node3, rect(100.0, 450.0, 100.0, 100.0), rect(100.0, 450.0, 100.0, 100.0), "case 2 node3");
    }
}

/// `RelativePanelUnitTests.VerifyPhysicallyImpossibleDefinitions` (RelativePanelUnitTests.cs:2209-2235):
/// over-constrained rects stay negative, as WinUI's unclamped graph arithmetic produces.
#[test]
fn verify_physically_impossible_definitions() {
    let available = size(2000.0, 2000.0);
    let final_rect = rect(0.0, 0.0, 200.0, 100.0);
    let mut graph = RPGraph::new();
    let node0 = add_node_to_graph(&mut graph, 100.0, 100.0);
    let node1 = add_node_to_graph(&mut graph, 100.0, 100.0);
    graph.node_mut(node0).set_align_top_with_panel_constraint(true);
    graph.node_mut(node1).set_right_of_constraint(Some(node0));
    graph.node_mut(node1).set_left_of_constraint(Some(node0));
    graph.node_mut(node1).set_above_constraint(Some(node0));
    graph.node_mut(node1).set_below_constraint(Some(node0));

    graph.measure_nodes(available).expect("measure nodes");
    graph.arrange_nodes(final_rect);
    let node = graph.node(node1);
    assert!(node.measure_rect.width < 0.0, "measure width < 0");
    assert!(node.arrange_rect.width < 0.0, "arrange width < 0");
    assert!(node.measure_rect.height < 0.0, "measure height < 0");
    assert!(node.arrange_rect.height < 0.0, "arrange height < 0");
}
