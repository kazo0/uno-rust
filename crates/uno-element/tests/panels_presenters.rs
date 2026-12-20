//! Viewbox and presenter layout tests (LAYT-02): oracle comparison at the four scales (D-02,
//! D-03) and the translated Uno suites (D-12).

mod support;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ffi::c_void;

use uno_base::Strong;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_CONTENTPRESENTER_FONTFAMILY, PROP_CONTENTPRESENTER_FONTSIZE,
    PROP_CONTENTPRESENTER_HORIZONTALCONTENTALIGNMENT, PROP_CONTENTPRESENTER_PADDING,
    PROP_CONTENTPRESENTER_VERTICALCONTENTALIGNMENT, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_MAXHEIGHT, PROP_FRAMEWORKELEMENT_MINHEIGHT,
    PROP_FRAMEWORKELEMENT_MINWIDTH, PROP_FRAMEWORKELEMENT_NAME,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_ITEMSPRESENTER_FOOTER, PROP_ITEMSPRESENTER_HEADER, PROP_ITEMSPRESENTER_PADDING,
    PROP_SCROLLCONTENTPRESENTER_CANCONTENTRENDEROUTSIDEBOUNDS,
    PROP_SCROLLCONTENTPRESENTER_CANHORIZONTALLYSCROLL,
    PROP_SCROLLCONTENTPRESENTER_CANVERTICALLYSCROLL, PROP_VIEWBOX_STRETCH,
    PROP_VIEWBOX_STRETCHDIRECTION,
};
use uno_props::{DependencyObject, Value};
use uno_types::{RectF, SizeF, Thickness};

use uno_element::{
    Border, ContentPresenter, FontFamily, FrameworkElement, Grid, ItemsPresenter, RoutedEventArgs,
    ScrollContentPresenter, StackPanel, TextBlock, UIElement, Viewbox,
};

const SCALES: [f32; 4] = [1.00, 1.25, 1.50, 1.75];

const STRETCH_NONE: i64 = 0;
const STRETCH_FILL: i64 = 1;
const STRETCH_UNIFORM: i64 = 2;
const STRETCH_UNIFORMTOFILL: i64 = 3;

const DIRECTION_UPONLY: i64 = 0;
const DIRECTION_DOWNONLY: i64 = 1;
const DIRECTION_BOTH: i64 = 2;

fn size(width: f32, height: f32) -> SizeF {
    SizeF { width, height }
}

fn rect(x: f32, y: f32, width: f32, height: f32) -> RectF {
    RectF {
        x,
        y,
        width,
        height,
    }
}

fn set_bool(element: &DependencyObject, property: u32, value: bool) {
    element
        .set_value(PropertyIndex(property), Value::Bool(value))
        .expect("bool property");
}

fn set_name(element: &DependencyObject, name: &str) {
    element
        .set_value(PropertyIndex(PROP_FRAMEWORKELEMENT_NAME), Value::Str(name.into()))
        .expect("Name property");
}

// --- Viewbox oracle scene ----------------------------------------------------------------

fn viewbox_scene(
    scale: f32,
) -> (support::TestRoot, HashMap<String, Strong<DependencyObject>>) {
    support::slot_panel::clear();
    let root = support::TestRoot::new(size(560.0, 480.0), scale);
    let slot_panel = support::slot_panel::create();
    set_name(&slot_panel, "root");
    let mut nodes: HashMap<String, Strong<DependencyObject>> = HashMap::new();
    nodes.insert("root".to_string(), slot_panel.clone());

    let stretches = [
        (STRETCH_NONE, "0"),
        (STRETCH_FILL, "1"),
        (STRETCH_UNIFORM, "2"),
        (STRETCH_UNIFORMTOFILL, "3"),
    ];
    let directions = [
        (DIRECTION_UPONLY, "0"),
        (DIRECTION_DOWNONLY, "1"),
        (DIRECTION_BOTH, "2"),
    ];

    for (s, s_name) in stretches {
        for (d, d_name) in directions {
            let x = directions.iter().position(|(v, _)| *v == d).unwrap() as f32 * 176.0;
            let y = s as f32 * 112.0;
            add_viewbox(
                &slot_panel,
                &mut nodes,
                &format!("vb_{s_name}_{d_name}_a"),
                &format!("c_{s_name}_{d_name}_a"),
                s,
                d,
                size(120.0, 88.0),
                rect(x, y, 120.0, 88.0),
            );
            add_viewbox(
                &slot_panel,
                &mut nodes,
                &format!("vb_{s_name}_{d_name}_b"),
                &format!("c_{s_name}_{d_name}_b"),
                s,
                d,
                size(24.0, 8.0),
                rect(x + 128.0, y + 24.0, 24.0, 8.0),
            );
        }
    }

    root.set_content(&slot_panel);
    (root, nodes)
}

#[allow(clippy::too_many_arguments)]
fn add_viewbox(
    slot_panel: &Strong<DependencyObject>,
    nodes: &mut HashMap<String, Strong<DependencyObject>>,
    name: &str,
    child_name: &str,
    stretch: i64,
    direction: i64,
    available: SizeF,
    slot: RectF,
) {
    let child = Border::create();
    set_name(&child, child_name);
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);

    let viewbox = Viewbox::create();
    set_name(&viewbox, name);
    support::set_enum(&viewbox, PROP_VIEWBOX_STRETCH, stretch);
    support::set_enum(&viewbox, PROP_VIEWBOX_STRETCHDIRECTION, direction);
    Viewbox::set_child(&viewbox, Some(&child)).expect("Viewbox.Child");
    nodes.insert(name.to_string(), viewbox.clone());
    nodes.insert(child_name.to_string(), child);

    support::slot_panel::add(slot_panel, viewbox, available, slot);
}

/// `CViewbox::ComputeScaleFactor` (`Viewbox.cpp:76-162`) transcribed independently of the port
/// for the expected child visual scale (the oracle records layout numbers, not the transform).
fn expected_viewbox_scale(
    stretch: i64,
    direction: i64,
    available: SizeF,
    content: SizeF,
) -> (f32, f32) {
    let mut scale_x = 1.0f32;
    let mut scale_y = 1.0f32;
    let is_constrained_width = !available.width.is_infinite();
    let is_constrained_height = !available.height.is_infinite();
    if stretch != STRETCH_NONE && (is_constrained_width || is_constrained_height) {
        scale_x = if content.width == 0.0 {
            0.0
        } else {
            available.width / content.width
        };
        scale_y = if content.height == 0.0 {
            0.0
        } else {
            available.height / content.height
        };
        if !is_constrained_width {
            scale_x = scale_y;
        } else if !is_constrained_height {
            scale_y = scale_x;
        } else {
            match stretch {
                STRETCH_UNIFORM => {
                    let factor = scale_x.min(scale_y);
                    scale_x = factor;
                    scale_y = factor;
                }
                STRETCH_UNIFORMTOFILL => {
                    let factor = scale_x.max(scale_y);
                    scale_x = factor;
                    scale_y = factor;
                }
                _ => {}
            }
        }
        match direction {
            DIRECTION_UPONLY => {
                scale_x = scale_x.max(1.0);
                scale_y = scale_y.max(1.0);
            }
            DIRECTION_DOWNONLY => {
                scale_x = scale_x.min(1.0);
                scale_y = scale_y.min(1.0);
            }
            _ => {}
        }
    }
    (scale_x, scale_y)
}

/// `Viewbox.cpp:76-315` / Uno `Viewbox.cs`: desired size, child slot and the child visual's
/// layout-transform scale match the Uno oracle at four scales.
#[test]
fn viewbox_stretch_matches_oracle() {
    for scale in SCALES {
        let (root, nodes) = viewbox_scene(scale);
        root.layout().expect("layout");
        let oracle = support::oracle("viewbox-stretch", scale);
        support::assert_node(&nodes["root"], &oracle, "root", scale);

        for s in 0..4 {
            for d in 0..3 {
                for suffix in ["a", "b"] {
                    let vb_name = format!("vb_{s}_{d}_{suffix}");
                    let child_name = format!("c_{s}_{d}_{suffix}");
                    let viewbox = &nodes[&vb_name];
                    let child = &nodes[&child_name];
                    support::assert_node_with_offset(
                        viewbox,
                        &oracle,
                        &vb_name,
                        scale,
                        viewbox_offset_override(scale, &vb_name),
                    );
                    support::assert_node(child, &oracle, &child_name, scale);

                    let child_expected = oracle.node(&child_name);
                    let content = size(
                        child_expected.desired[0] as f32,
                        child_expected.desired[1] as f32,
                    );
                    let available = if suffix == "a" {
                        size(120.0, 88.0)
                    } else {
                        size(24.0, 8.0)
                    };
                    // MeasureCore layout-rounds the unclipped desired size, and ArrangeOverride
                    // recomputes the scale from that rounded desired size (Viewbox.cpp:290-295).
                    let (measure_scale_x, measure_scale_y) =
                        expected_viewbox_scale(s, d, available, content);
                    let round = |value: f32| -> f32 {
                        if !value.is_finite() {
                            return value;
                        }
                        let scaled = f64::from(value) * f64::from(scale);
                        ((scaled + 0.5).floor() / f64::from(scale)) as f32
                    };
                    let unclipped = size(
                        round(measure_scale_x * content.width),
                        round(measure_scale_y * content.height),
                    );
                    let (expected_scale_x, expected_scale_y) =
                        expected_viewbox_scale(s, d, unclipped, content);
                    let transform = uno_element::UIElement::layout_transform(child)
                        .expect("child layout transform");
                    assert!(
                        transform[0].is_finite() && transform[3].is_finite(),
                        "{vb_name} scale at {scale} is finite"
                    );
                    assert_eq!(
                        transform[0], expected_scale_x,
                        "{vb_name} scaleX at {scale}"
                    );
                    assert_eq!(
                        transform[3], expected_scale_y,
                        "{vb_name} scaleY at {scale}"
                    );
                    // The visual carries the same scale on its transform matrix.
                    let matrix = uno_element::UIElement::visual(child).transform_matrix();
                    assert_eq!(matrix[0], expected_scale_x, "{vb_name} visual scaleX at {scale}");
                    assert_eq!(matrix[5], expected_scale_y, "{vb_name} visual scaleY at {scale}");
                }
            }
        }
    }
}

/// D-02 overrides: offsets where WinUI's f32 arithmetic differs from Uno's f64 oracle value.
/// Each entry is `(scale, node, offset_override)`; see `tracking/deviations/03-18-presenters-viewbox.md`.
fn viewbox_offset_override(scale: f32, name: &str) -> Option<(f32, f32)> {
    match (scale, name) {
        // 1.25: 176 + (120 - 50.4000015f32) / 2 = 210.800003f32 -> *1.25 = 263.500004 -> round 264 -> 211.2.
        (1.25, "vb_0_1_a" | "vb_1_1_a" | "vb_2_1_a" | "vb_3_1_a") => Some((211.2, match name {
            "vb_0_1_a" => 34.4,
            "vb_1_1_a" => 146.4,
            "vb_2_1_a" => 258.4,
            _ => 370.4,
        })),
        // 1.25: 128 + (24 - 50.4000015f32) / 2 = 114.800003f32 -> *1.25 = 143.500004 -> round 144 -> 115.2.
        (1.25, "vb_0_0_b" | "vb_1_0_b" | "vb_2_0_b" | "vb_3_0_b") => Some((115.2, match name {
            "vb_0_0_b" => 18.4,
            "vb_1_0_b" => 130.4,
            "vb_2_0_b" => 242.4,
            _ => 354.4,
        })),
        // 1.25: 352 + (120 - 221.600006f32) / 2 = 301.200012f32 -> *1.25 = 376.500015 -> round 377 -> 301.6.
        (1.25, "vb_3_2_a") => Some((301.6, 336.0)),
        _ => None,
    }
}

/// T-03-40: `ComputeScaleFactor`'s zero-size guard keeps a 0x0 child from producing an
/// infinite or NaN transform.
#[test]
fn viewbox_zero_size_child_scale_is_finite() {
    support::slot_panel::clear();
    let root = support::TestRoot::new(size(200.0, 100.0), 1.0);
    let slot_panel = support::slot_panel::create();
    let child = Border::create();
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_WIDTH, 0.0);
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_HEIGHT, 0.0);
    let viewbox = Viewbox::create();
    Viewbox::set_child(&viewbox, Some(&child)).expect("Viewbox.Child");
    support::slot_panel::add(&slot_panel, viewbox.clone(), size(120.0, 90.0), rect(0.0, 0.0, 120.0, 90.0));
    root.set_content(&slot_panel);
    root.layout().expect("layout");

    assert_eq!(uno_element::UIElement::desired_size(&viewbox), size(0.0, 0.0));
    let transform = uno_element::UIElement::layout_transform(&child).expect("transform");
    for value in transform {
        assert!(value.is_finite(), "zero-size child transform {value} is finite");
    }
    assert_eq!(transform[0], 0.0, "zero-size child scaleX");
    assert_eq!(transform[3], 0.0, "zero-size child scaleY");
    let matrix = uno_element::UIElement::visual(&child).transform_matrix();
    assert!(matrix.iter().all(|value| value.is_finite()), "visual matrix is finite");
}

// --- Translated Uno RuntimeTests Given_Viewbox.cs ---------------------------------------

/// Computes an element's on-screen bounds from its visual's world matrix (the Rust counterpart
/// of `GetOnScreenBounds` in the Uno test).
fn visual_bounds(element: &Strong<DependencyObject>) -> RectF {
    let visual = uno_element::UIElement::visual(element);
    let size = uno_element::UIElement::render_size(element);
    let m = visual.total_matrix();
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for (x, y) in [
        (0.0, 0.0),
        (size.width, 0.0),
        (0.0, size.height),
        (size.width, size.height),
    ] {
        let px = x * m[0] + y * m[4] + m[12];
        let py = x * m[1] + y * m[5] + m[13];
        min_x = min_x.min(px);
        min_y = min_y.min(py);
        max_x = max_x.max(px);
        max_y = max_y.max(py);
    }
    rect(min_x, min_y, max_x - min_x, max_y - min_y)
}

/// `Given_Viewbox.When_ContentShouldCenter_WithMinWidth` (RuntimeTests Given_Viewbox.cs:22-66):
/// a Viewbox with MaxHeight 160 / MinWidth 160 around a 160x200 Grid centers its 20-wide child
/// concentrically with an 8-wide sibling in the outer 340x180 Grid.
#[test]
fn when_content_should_center_with_min_width() {
    let root = support::TestRoot::new(size(340.0, 180.0), 1.0);
    let outer = Grid::create();
    support::set_f64(&outer, PROP_FRAMEWORKELEMENT_WIDTH, 340.0);
    support::set_f64(&outer, PROP_FRAMEWORKELEMENT_HEIGHT, 180.0);

    let inner_grid = Grid::create();
    support::set_f64(&inner_grid, PROP_FRAMEWORKELEMENT_WIDTH, 160.0);
    support::set_f64(&inner_grid, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    let pink = Border::create();
    support::set_f64(&pink, PROP_FRAMEWORKELEMENT_WIDTH, 20.0);
    support::append_child(&inner_grid, &pink);

    let viewbox = Viewbox::create();
    support::set_f64(&viewbox, PROP_FRAMEWORKELEMENT_MAXHEIGHT, 160.0);
    support::set_f64(&viewbox, PROP_FRAMEWORKELEMENT_MINWIDTH, 160.0);
    Viewbox::set_child(&viewbox, Some(&inner_grid)).expect("Viewbox.Child");
    support::append_child(&outer, &viewbox);

    let white = Border::create();
    support::set_f64(&white, PROP_FRAMEWORKELEMENT_WIDTH, 8.0);
    support::set_thickness(
        &white,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Thickness {
            left: 0.0,
            top: 40.0,
            right: 0.0,
            bottom: 40.0,
        },
    );
    support::append_child(&outer, &white);

    root.set_content(&outer);
    let factory = uno_gfx_skia::SkiaDrawingFactory::load_default().expect("load skia");
    uno_element::composition_target::frame(&root.content_root(), &factory, 0).expect("frame");

    let pink_bounds = visual_bounds(&pink);
    let white_bounds = visual_bounds(&white);
    let contained = white_bounds.x >= pink_bounds.x - 0.01
        && white_bounds.y >= pink_bounds.y - 0.01
        && white_bounds.x + white_bounds.width <= pink_bounds.x + pink_bounds.width + 0.01
        && white_bounds.y + white_bounds.height <= pink_bounds.y + pink_bounds.height + 0.01;
    assert!(
        contained,
        "WhiteRect {white_bounds:?} should be contained within PinkRect {pink_bounds:?}"
    );
}

// --- ContentPresenter / ItemsPresenter oracle scene --------------------------------------

fn presenters_scene(
    scale: f32,
) -> (support::TestRoot, HashMap<&'static str, Strong<DependencyObject>>) {
    support::slot_panel::clear();
    let root = support::TestRoot::new(size(420.0, 240.0), scale);
    let slot_panel = support::slot_panel::create();
    set_name(&slot_panel, "root");
    let mut nodes: HashMap<&'static str, Strong<DependencyObject>> = HashMap::new();
    nodes.insert("root", slot_panel.clone());

    // ContentPresenter with UIElement content, padding and Center/Bottom content alignment.
    let cp_elem_child = Border::create();
    set_name(&cp_elem_child, "cp_elem_child");
    support::set_f64(&cp_elem_child, PROP_FRAMEWORKELEMENT_WIDTH, 60.0);
    support::set_f64(&cp_elem_child, PROP_FRAMEWORKELEMENT_HEIGHT, 24.0);
    let cp_elem = ContentPresenter::create();
    set_name(&cp_elem, "cp_elem");
    support::set_thickness(
        &cp_elem,
        PROP_CONTENTPRESENTER_PADDING,
        Thickness {
            left: 4.0,
            top: 2.0,
            right: 4.0,
            bottom: 2.0,
        },
    );
    support::set_enum(&cp_elem, PROP_CONTENTPRESENTER_HORIZONTALCONTENTALIGNMENT, 1);
    support::set_enum(&cp_elem, PROP_CONTENTPRESENTER_VERTICALCONTENTALIGNMENT, 2);
    ContentPresenter::set_content(&cp_elem, Value::Object(cp_elem_child.clone()))
        .expect("ContentPresenter.Content");
    nodes.insert("cp_elem", cp_elem.clone());
    nodes.insert("cp_elem_child", cp_elem_child);
    support::slot_panel::add(
        &slot_panel,
        cp_elem,
        size(120.0, 80.0),
        rect(0.0, 0.0, 120.0, 80.0),
    );

    // ContentPresenter with string content shown through the generated TextBlock.
    let cp_string = ContentPresenter::create();
    set_name(&cp_string, "cp_string");
    support::set_thickness(
        &cp_string,
        PROP_CONTENTPRESENTER_PADDING,
        Thickness {
            left: 6.0,
            top: 4.0,
            right: 6.0,
            bottom: 4.0,
        },
    );
    cp_string
        .set_value(
            PropertyIndex(PROP_CONTENTPRESENTER_FONTFAMILY),
            Value::Object(FontFamily::create("Open Sans")),
        )
        .expect("ContentPresenter.FontFamily");
    support::set_f64(&cp_string, PROP_CONTENTPRESENTER_FONTSIZE, 14.0);
    ContentPresenter::set_content(&cp_string, Value::Str("Hi".into())).expect("Content");
    nodes.insert("cp_string", cp_string.clone());
    support::slot_panel::add(
        &slot_panel,
        cp_string,
        size(120.0, 60.0),
        rect(140.0, 0.0, 120.0, 60.0),
    );

    // ItemsPresenter with padding and a two-item StackPanel items panel.
    let ip = ItemsPresenter::create();
    set_name(&ip, "ip");
    support::set_thickness(
        &ip,
        PROP_ITEMSPRESENTER_PADDING,
        Thickness {
            left: 12.0,
            top: 8.0,
            right: 12.0,
            bottom: 8.0,
        },
    );
    let panel = StackPanel::create();
    set_name(&panel, "ip_panel");
    let ip_i0 = Border::create();
    set_name(&ip_i0, "ip_i0");
    support::set_f64(&ip_i0, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    support::set_f64(&ip_i0, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    let ip_i1 = Border::create();
    set_name(&ip_i1, "ip_i1");
    support::set_f64(&ip_i1, PROP_FRAMEWORKELEMENT_WIDTH, 30.0);
    support::set_f64(&ip_i1, PROP_FRAMEWORKELEMENT_HEIGHT, 15.0);
    support::append_child(&panel, &ip_i0);
    support::append_child(&panel, &ip_i1);
    ItemsPresenter::set_items_panel(&ip, Some(panel.clone()));
    nodes.insert("ip", ip.clone());
    nodes.insert("ip_panel", panel);
    nodes.insert("ip_i0", ip_i0);
    nodes.insert("ip_i1", ip_i1);
    support::slot_panel::add(
        &slot_panel,
        ip,
        size(100.0, 120.0),
        rect(280.0, 0.0, 100.0, 120.0),
    );

    root.set_content(&slot_panel);
    (root, nodes)
}

/// ContentPresenter layout with UIElement content, Padding and Horizontal/VerticalContentAlignment
/// matches the oracle at four scales (`ContentPresenter.cpp:831-925`, Uno `ContentPresenter.cs:1105-1235`).
#[test]
fn content_presenter_content_alignment_matches_oracle() {
    support::install_committed_fonts();
    for scale in SCALES {
        let (root, nodes) = presenters_scene(scale);
        root.layout().expect("layout");
        let oracle = support::oracle("presenters-content", scale);
        for name in ["root", "cp_elem", "cp_elem_child"] {
            support::assert_node(nodes.get(name).expect("scene node"), &oracle, name, scale);
        }
    }
}

/// String content is presented through a generated TextBlock whose desired size matches the
/// oracle at four scales (`ContentPresenter.cpp:1156-1200`, Uno `ContentPresenter.cs:1044-1060`).
#[test]
fn content_presenter_string_content_matches_oracle() {
    support::install_committed_fonts();
    for scale in SCALES {
        let (root, nodes) = presenters_scene(scale);
        root.layout().expect("layout");
        let oracle = support::oracle("presenters-content", scale);
        support::assert_node(&nodes["cp_string"], &oracle, "cp_string", scale);
        let text_block = ContentPresenter::child(&nodes["cp_string"]).expect("generated TextBlock");
        match TextBlock::text(&text_block) {
            Value::Str(text) => assert_eq!(&*text, "Hi", "generated TextBlock text at {scale}"),
            other => panic!("generated TextBlock text is not a string: {other:?}"),
        }
    }
}

/// ItemsPresenter with Padding and no header/footer passes its panel child through with padding
/// (`ItemsPresenter.cs:360-425`), matching the oracle at four scales.
#[test]
fn items_presenter_padding_matches_oracle() {
    support::install_committed_fonts();
    for scale in SCALES {
        let (root, nodes) = presenters_scene(scale);
        root.layout().expect("layout");
        let oracle = support::oracle("presenters-content", scale);
        for name in ["ip", "ip_panel", "ip_i0", "ip_i1"] {
            support::assert_node(nodes.get(name).expect("scene node"), &oracle, name, scale);
        }
    }
}

// --- ContentPresenter behaviour ----------------------------------------------------------

thread_local! {
    static CP_UNLOADED_COUNT: Cell<u32> = const { Cell::new(0) };
}

extern "C" fn on_cp_unloaded(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    CP_UNLOADED_COUNT.with(|count| count.set(count.get() + 1));
}

/// Replacing Content removes the old child from the live tree (Unloaded fires) and hosts the
/// new one.
#[test]
fn content_presenter_replace_content_unloads_old_child() {
    let root = support::TestRoot::new(size(200.0, 100.0), 1.0);
    let presenter = ContentPresenter::create();
    let old = Border::create();
    let new = Border::create();
    ContentPresenter::set_content(&presenter, Value::Object(old.clone())).expect("content");
    root.set_content(&presenter);
    UIElement::add_handler(
        &old,
        FrameworkElement::UNLOADED,
        on_cp_unloaded,
        std::ptr::null_mut(),
        None,
        false,
    );
    CP_UNLOADED_COUNT.with(|count| count.set(0));

    assert_eq!(
        ContentPresenter::child(&presenter).map(|child| child.ptr_eq(&old)),
        Some(true),
        "old content hosted"
    );
    assert!(
        old.parent().is_some_and(|parent| parent.ptr_eq(&presenter)),
        "old content parented to the presenter"
    );

    ContentPresenter::set_content(&presenter, Value::Object(new.clone())).expect("replace");
    root.pump();
    assert_eq!(CP_UNLOADED_COUNT.with(Cell::get), 1, "old child Unloaded fires");
    assert!(old.parent().is_none(), "old child detached from the presenter");
    assert_eq!(
        ContentPresenter::child(&presenter).map(|child| child.ptr_eq(&new)),
        Some(true),
        "new content hosted"
    );
    assert!(
        new.parent().is_some_and(|parent| parent.ptr_eq(&presenter)),
        "new content parented to the presenter"
    );
}

// --- Translated Uno RuntimeTests Given_ContentPresenter.cs ------------------------------

thread_local! {
    static CP_PADDING_SUT: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

extern "C" fn on_cp_padding_size_changed(
    _ctx: *mut c_void,
    _sender: &DependencyObject,
    _args: &mut RoutedEventArgs,
) {
    CP_PADDING_SUT.with(|cell| {
        if let Some(sut) = cell.borrow().as_ref() {
            support::set_thickness(
                sut,
                PROP_CONTENTPRESENTER_PADDING,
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

/// `Given_ContentPresenter.When_Padding_Set_In_SizeChanged` (RuntimeTests
/// Given_ContentPresenter.cs:29-52).
#[test]
fn when_padding_set_in_size_changed() {
    let root = support::TestRoot::new(size(200.0, 200.0), 1.0);
    let sut = ContentPresenter::create();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    let content = Border::create();
    let inner = Border::create();
    Border::set_child(&content, Some(&inner)).expect("border child");
    ContentPresenter::set_content(&sut, Value::Object(content.clone())).expect("content");
    CP_PADDING_SUT.with(|cell| *cell.borrow_mut() = Some(sut.clone()));
    UIElement::add_handler(
        &sut,
        FrameworkElement::SIZE_CHANGED,
        on_cp_padding_size_changed,
        std::ptr::null_mut(),
        None,
        false,
    );
    root.set_content(&sut);
    root.layout().expect("layout");
    assert_eq!(
        UIElement::layout_offset(&content).y,
        200.0,
        "child offset Y after padding set in SizeChanged"
    );
    CP_PADDING_SUT.with(|cell| *cell.borrow_mut() = None);
}

/// `Given_ContentPresenter.When_Content_Alignment_Set_Default_Alignment_Not_Overriden`
/// (RuntimeTests Given_ContentPresenter.cs:54-66).
#[test]
fn when_content_alignment_set_default_alignment_not_overriden() {
    let content_presenter = ContentPresenter::create();
    support::set_enum(
        &content_presenter,
        PROP_CONTENTPRESENTER_HORIZONTALCONTENTALIGNMENT,
        1,
    );
    let border = Border::create();
    ContentPresenter::set_content(&content_presenter, Value::Object(border.clone())).expect("content");
    assert!(
        matches!(
            content_presenter.get_value(PropertyIndex(PROP_CONTENTPRESENTER_HORIZONTALCONTENTALIGNMENT)),
            Value::Enum(1)
        ),
        "HorizontalContentAlignment stays Center"
    );
    assert!(
        matches!(
            border.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT)),
            Value::Enum(3)
        ),
        "Border.HorizontalAlignment stays Stretch"
    );
}

/// `Given_ContentPresenter.When_Content_Aligned_Position_And_Size` (RuntimeTests
/// Given_ContentPresenter.cs:418-448): the full outer x inner alignment matrix.
#[test]
fn when_content_aligned_position_and_size() {
    // (expected_x, expected_y, expected_width, expected_height) from the Uno test's GetAlignments.
    for outer_h in 0..4i64 {
        for outer_v in 0..4i64 {
            for inner_h in 0..4i64 {
                for inner_v in 0..4i64 {
                    let expected_x = match outer_h {
                        1 => 50.0, // Center
                        2 => 100.0, // Right
                        3 if inner_h == 1 => 50.0, // Stretch + inner Center
                        3 if inner_h == 2 => 100.0, // Stretch + inner Right
                        _ => 0.0,
                    };
                    let expected_y = match outer_v {
                        1 => 50.0,
                        2 => 100.0,
                        3 if inner_v == 1 => 50.0,
                        3 if inner_v == 2 => 100.0,
                        _ => 0.0,
                    };
                    let expected_width = if outer_h == 3 && inner_h == 3 { 200.0 } else { 100.0 };
                    let expected_height = if outer_v == 3 && inner_v == 3 { 200.0 } else { 100.0 };

                    let root = support::TestRoot::new(size(200.0, 200.0), 1.0);
                    let content_presenter = ContentPresenter::create();
                    support::set_enum(
                        &content_presenter,
                        PROP_CONTENTPRESENTER_HORIZONTALCONTENTALIGNMENT,
                        outer_h,
                    );
                    support::set_enum(
                        &content_presenter,
                        PROP_CONTENTPRESENTER_VERTICALCONTENTALIGNMENT,
                        outer_v,
                    );
                    support::set_f64(&content_presenter, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
                    support::set_f64(&content_presenter, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
                    let border = Border::create();
                    support::set_enum(&border, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, inner_h);
                    support::set_enum(&border, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, inner_v);
                    support::set_f64(&border, PROP_FRAMEWORKELEMENT_MINWIDTH, 100.0);
                    support::set_f64(&border, PROP_FRAMEWORKELEMENT_MINHEIGHT, 100.0);
                    ContentPresenter::set_content(&content_presenter, Value::Object(border.clone()))
                        .expect("content");
                    root.set_content(&content_presenter);
                    root.layout().expect("layout");

                    let offset = UIElement::layout_offset(&border);
                    assert_eq!(
                        (offset.x, offset.y),
                        (expected_x, expected_y),
                        "offset for outer ({outer_h},{outer_v}) inner ({inner_h},{inner_v})"
                    );
                    let render = UIElement::render_size(&border);
                    assert_eq!(
                        (render.width, render.height),
                        (expected_width, expected_height),
                        "size for outer ({outer_h},{outer_v}) inner ({inner_h},{inner_v})"
                    );
                }
            }
        }
    }
}

// --- Translated Uno RuntimeTests Given_ItemsPresenter.cs ---------------------------------

/// `Given_ItemsPresenter.When_Vertical_With_Padding_Only_Panel` (RuntimeTests
/// Given_ItemsPresenter.cs:25-129), layout numbers only (snap points are Phase 7).
#[test]
fn when_vertical_with_padding_only_panel() {
    support::slot_panel::clear();
    let root = support::TestRoot::new(size(300.0, 300.0), 1.0);
    let slot_panel = support::slot_panel::create();
    let ip = ItemsPresenter::create();
    support::set_thickness(
        &ip,
        PROP_ITEMSPRESENTER_PADDING,
        Thickness {
            left: 50.0,
            top: 50.0,
            right: 50.0,
            bottom: 50.0,
        },
    );
    let panel = StackPanel::create();
    let mut items = Vec::new();
    for _ in 0..3 {
        let item = Border::create();
        support::set_f64(&item, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
        support::set_f64(&item, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
        support::set_thickness(
            &item,
            PROP_FRAMEWORKELEMENT_MARGIN,
            Thickness {
                left: 5.0,
                top: 5.0,
                right: 5.0,
                bottom: 5.0,
            },
        );
        support::append_child(&panel, &item);
        items.push(item);
    }
    ItemsPresenter::set_items_panel(&ip, Some(panel.clone()));
    support::slot_panel::add(
        &slot_panel,
        ip.clone(),
        size(150.0, 250.0),
        rect(0.0, 0.0, 150.0, 250.0),
    );
    root.set_content(&slot_panel);
    root.layout().expect("layout");

    assert_eq!(UIElement::desired_size(&ip), size(150.0, 250.0), "ItemsPresenter desired size");
    assert_eq!(
        UIElement::layout_slot(&ip).expect("ip arranged"),
        rect(0.0, 0.0, 150.0, 250.0),
        "ItemsPresenter layout slot"
    );
    assert_eq!(
        UIElement::layout_slot(&panel).expect("panel arranged"),
        rect(50.0, 50.0, 50.0, 200.0),
        "items panel layout slot"
    );
    assert_eq!(
        UIElement::layout_slot(&items[0]).expect("item1 arranged"),
        rect(0.0, 0.0, 50.0, 50.0),
        "item1 layout slot"
    );
    assert_eq!(
        UIElement::layout_slot(&items[1]).expect("item2 arranged"),
        rect(0.0, 50.0, 50.0, 50.0),
        "item2 layout slot"
    );

    // Snap points (`IScrollSnapPointsInfo`, Given_ItemsPresenter.cs:83-128).
    for alignment in [0, 1, 2] {
        assert_eq!(
            ItemsPresenter::get_irregular_snap_points(&ip, 1, alignment),
            None,
            "horizontal snap points are null on a vertical ItemsPresenter"
        );
    }
    assert_eq!(
        ItemsPresenter::get_irregular_snap_points(&ip, 0, 0).expect("vertical near"),
        vec![0.0, 50.0, 100.0],
        "vertical near snap points"
    );
    assert_eq!(
        ItemsPresenter::get_irregular_snap_points(&ip, 0, 2).expect("vertical far"),
        vec![50.0, 100.0, 150.0],
        "vertical far snap points"
    );
    assert_eq!(
        ItemsPresenter::get_irregular_snap_points(&ip, 0, 1).expect("vertical center"),
        vec![25.0, 75.0, 125.0],
        "vertical center snap points"
    );
}

/// `Given_ItemsPresenter.When_Header_Height_Changed` (RuntimeTests Given_ItemsPresenter.cs:1011-1053).
#[test]
fn when_header_height_changed() {
    let root = support::TestRoot::new(size(300.0, 400.0), 1.0);
    let ip = ItemsPresenter::create();
    let panel = StackPanel::create();
    ItemsPresenter::set_items_panel(&ip, Some(panel));
    let header = TextBlock::create();
    TextBlock::set_text(&header, Value::Str("Before".into())).expect("Text");
    support::set_f64(&header, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    ip.set_value(PropertyIndex(PROP_ITEMSPRESENTER_HEADER), Value::Object(header))
        .expect("Header");
    root.set_content(&ip);
    root.layout().expect("layout");

    let header_host = ItemsPresenter::header_host(&ip).expect("header host");
    let before = UIElement::layout_slot(&header_host).expect("header arranged");
    assert_eq!(before.height, 100.0, "header slot height before");

    let replacement = TextBlock::create();
    TextBlock::set_text(&replacement, Value::Str("After".into())).expect("Text");
    support::set_f64(&replacement, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    ip.set_value(
        PropertyIndex(PROP_ITEMSPRESENTER_HEADER),
        Value::Object(replacement),
    )
    .expect("Header");
    root.layout().expect("layout");
    let after = UIElement::layout_slot(&header_host).expect("header arranged");
    assert_eq!(after.height, before.height + 100.0, "header slot height after");
}

/// `Given_ItemsPresenter.When_Footer_Height_Changed` (RuntimeTests Given_ItemsPresenter.cs:1055-1097).
#[test]
fn when_footer_height_changed() {
    let root = support::TestRoot::new(size(300.0, 400.0), 1.0);
    let ip = ItemsPresenter::create();
    let panel = StackPanel::create();
    ItemsPresenter::set_items_panel(&ip, Some(panel));
    let footer = TextBlock::create();
    TextBlock::set_text(&footer, Value::Str("Before".into())).expect("Text");
    support::set_f64(&footer, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    ip.set_value(PropertyIndex(PROP_ITEMSPRESENTER_FOOTER), Value::Object(footer))
        .expect("Footer");
    root.set_content(&ip);
    root.layout().expect("layout");

    let footer_host = ItemsPresenter::footer_host(&ip).expect("footer host");
    let before = UIElement::layout_slot(&footer_host).expect("footer arranged");
    assert_eq!(before.y, 300.0, "footer slot top before");

    let replacement = TextBlock::create();
    TextBlock::set_text(&replacement, Value::Str("After".into())).expect("Text");
    support::set_f64(&replacement, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    ip.set_value(
        PropertyIndex(PROP_ITEMSPRESENTER_FOOTER),
        Value::Object(replacement),
    )
    .expect("Footer");
    root.layout().expect("layout");
    let after = UIElement::layout_slot(&footer_host).expect("footer arranged");
    assert_eq!(after.y, before.y - 100.0, "footer slot top after");
}

/// `When_Vertical_With_Padding_Header_Footer` layout numbers (RuntimeTests
/// Given_ItemsPresenter.cs:131-227), built directly on ItemsPresenter (no ItemsControl template).
#[test]
fn items_presenter_header_footer_stacking() {
    support::slot_panel::clear();
    let root = support::TestRoot::new(size(290.0, 290.0), 1.0);
    let slot_panel = support::slot_panel::create();
    let ip = ItemsPresenter::create();
    support::set_thickness(
        &ip,
        PROP_ITEMSPRESENTER_PADDING,
        Thickness {
            left: 100.0,
            top: 100.0,
            right: 100.0,
            bottom: 100.0,
        },
    );
    let header = Border::create();
    support::set_f64(&header, PROP_FRAMEWORKELEMENT_WIDTH, 30.0);
    support::set_f64(&header, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    let footer = Border::create();
    support::set_f64(&footer, PROP_FRAMEWORKELEMENT_WIDTH, 30.0);
    support::set_f64(&footer, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    ip.set_value(PropertyIndex(PROP_ITEMSPRESENTER_HEADER), Value::Object(header))
        .expect("Header");
    ip.set_value(PropertyIndex(PROP_ITEMSPRESENTER_FOOTER), Value::Object(footer))
        .expect("Footer");
    let panel = StackPanel::create();
    let item1 = Border::create();
    support::set_f64(&item1, PROP_FRAMEWORKELEMENT_WIDTH, 30.0);
    support::set_f64(&item1, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    support::set_thickness(&item1, PROP_FRAMEWORKELEMENT_MARGIN, Thickness { left: 1.0, top: 1.0, right: 1.0, bottom: 1.0 });
    let item2 = Border::create();
    support::set_f64(&item2, PROP_FRAMEWORKELEMENT_WIDTH, 30.0);
    support::set_f64(&item2, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    support::set_thickness(&item2, PROP_FRAMEWORKELEMENT_MARGIN, Thickness { left: 3.0, top: 3.0, right: 3.0, bottom: 3.0 });
    support::append_child(&panel, &item1);
    support::append_child(&panel, &item2);
    ItemsPresenter::set_items_panel(&ip, Some(panel.clone()));
    support::slot_panel::add(&slot_panel, ip.clone(), size(236.0, 288.0), rect(0.0, 0.0, 300.0, 400.0));
    root.set_content(&slot_panel);
    root.layout().expect("layout");

    let header_host = ItemsPresenter::header_host(&ip).expect("header host");
    let footer_host = ItemsPresenter::footer_host(&ip).expect("footer host");
    assert_eq!(UIElement::desired_size(&ip), size(236.0, 288.0), "ItemsPresenter desired size");
    assert_eq!(UIElement::layout_slot(&header_host).expect("header arranged"), rect(100.0, 100.0, 100.0, 20.0), "header slot");
    assert_eq!(UIElement::layout_slot(&panel).expect("panel arranged"), rect(100.0, 120.0, 100.0, 260.0), "panel slot");
    assert_eq!(UIElement::layout_slot(&footer_host).expect("footer arranged"), rect(100.0, 380.0, 100.0, 20.0), "footer slot");
    assert_eq!(UIElement::layout_slot(&item1).expect("item1 arranged"), rect(0.0, 0.0, 100.0, 42.0), "item1 slot");
    assert_eq!(UIElement::layout_slot(&item2).expect("item2 arranged"), rect(0.0, 42.0, 100.0, 46.0), "item2 slot");
}


// --- ScrollContentPresenter --------------------------------------------------------------

fn scroll_scene(
    scale: f32,
) -> (support::TestRoot, HashMap<&'static str, Strong<DependencyObject>>) {
    support::slot_panel::clear();
    let root = support::TestRoot::new(size(420.0, 240.0), scale);
    let slot_panel = support::slot_panel::create();
    set_name(&slot_panel, "root");
    let mut nodes: HashMap<&'static str, Strong<DependencyObject>> = HashMap::new();
    nodes.insert("root", slot_panel.clone());

    let child = Border::create();
    set_name(&child, "scp_child");
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
    let scp = ScrollContentPresenter::create();
    set_name(&scp, "scp");
    set_bool(&scp, PROP_SCROLLCONTENTPRESENTER_CANHORIZONTALLYSCROLL, true);
    set_bool(&scp, PROP_SCROLLCONTENTPRESENTER_CANVERTICALLYSCROLL, true);
    ContentPresenter::set_content(&scp, Value::Object(child.clone())).expect("Content");
    nodes.insert("scp", scp.clone());
    nodes.insert("scp_child", child);
    support::slot_panel::add(
        &slot_panel,
        scp,
        size(100.0, 80.0),
        rect(0.0, 140.0, 100.0, 80.0),
    );
    root.set_content(&slot_panel);
    (root, nodes)
}

/// With both axes scrollable the child is measured with infinity, the extent is the child's
/// desired size and the viewport is the arrange size (`ScrollContentPresenter_Partial.cpp:1610-2530`,
/// Uno `ScrollContentPresenter.cs:107-205`); the oracle records the same numbers.
#[test]
fn scroll_content_presenter_extent_matches_oracle() {
    for scale in SCALES {
        let (root, nodes) = scroll_scene(scale);
        root.layout().expect("layout");
        let oracle = support::oracle("presenters-content", scale);
        let scp = &nodes["scp"];
        support::assert_node(scp, &oracle, "scp", scale);
        support::assert_node(&nodes["scp_child"], &oracle, "scp_child", scale);
        assert_eq!(ScrollContentPresenter::extent_width(scp), 300.0, "extent width at {scale}");
        assert_eq!(ScrollContentPresenter::extent_height(scp), 300.0, "extent height at {scale}");
        assert_eq!(ScrollContentPresenter::viewport_width(scp), 100.0, "viewport width at {scale}");
        assert_eq!(ScrollContentPresenter::viewport_height(scp), 80.0, "viewport height at {scale}");
        assert_eq!(ScrollContentPresenter::horizontal_offset(scp), 0.0, "offset X at {scale}");
        assert_eq!(ScrollContentPresenter::vertical_offset(scp), 0.0, "offset Y at {scale}");
    }
}

/// Per-axis infinite measure: only a scrollable axis gets infinity.
#[test]
fn scroll_content_presenter_per_axis_infinite_measure() {
    let root = support::TestRoot::new(size(100.0, 80.0), 1.0);
    let child = Border::create();
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
    let scp = ScrollContentPresenter::create();
    set_bool(&scp, PROP_SCROLLCONTENTPRESENTER_CANHORIZONTALLYSCROLL, true);
    set_bool(&scp, PROP_SCROLLCONTENTPRESENTER_CANVERTICALLYSCROLL, false);
    ContentPresenter::set_content(&scp, Value::Object(child.clone())).expect("Content");
    root.set_content(&scp);
    root.layout().expect("layout");

    assert_eq!(ScrollContentPresenter::extent_width(&scp), 300.0, "horizontal extent");
    assert_eq!(ScrollContentPresenter::extent_height(&scp), 80.0, "vertical extent is the viewport");
    assert_eq!(ScrollContentPresenter::viewport_width(&scp), 100.0, "viewport width");
    assert_eq!(ScrollContentPresenter::viewport_height(&scp), 80.0, "viewport height");
    // Vertical offset is ignored when vertical scrolling is disabled.
    ScrollContentPresenter::set_vertical_offset(&scp, 40.0);
    root.layout().expect("layout");
    assert_eq!(ScrollContentPresenter::vertical_offset(&scp), 0.0, "vertical offset ignored");
}

/// Setting an offset arranges the child at the negated offset clamped to [0, extent - viewport];
/// NaN is treated as 0 (T-03-41).
#[test]
fn scroll_content_presenter_offset_clamp() {
    let root = support::TestRoot::new(size(100.0, 80.0), 1.0);
    let child = Border::create();
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
    let scp = ScrollContentPresenter::create();
    set_bool(&scp, PROP_SCROLLCONTENTPRESENTER_CANHORIZONTALLYSCROLL, true);
    set_bool(&scp, PROP_SCROLLCONTENTPRESENTER_CANVERTICALLYSCROLL, true);
    ContentPresenter::set_content(&scp, Value::Object(child.clone())).expect("Content");
    root.set_content(&scp);
    root.layout().expect("layout");

    ScrollContentPresenter::set_horizontal_offset(&scp, 500.0);
    ScrollContentPresenter::set_vertical_offset(&scp, -50.0);
    root.layout().expect("layout");
    assert_eq!(ScrollContentPresenter::horizontal_offset(&scp), 200.0, "offset X clamps to extent - viewport");
    assert_eq!(ScrollContentPresenter::vertical_offset(&scp), 0.0, "negative offset Y clamps to 0");
    let offset = UIElement::layout_offset(&child);
    assert_eq!((offset.x, offset.y), (-200.0, 0.0), "child arranged at the negated offset");
    let slot = UIElement::layout_slot(&child).expect("child arranged");
    assert_eq!((slot.x, slot.y), (-200.0, 0.0), "child slot at the negated offset");

    ScrollContentPresenter::set_horizontal_offset(&scp, 50.0);
    ScrollContentPresenter::set_vertical_offset(&scp, 500.0);
    root.layout().expect("layout");
    assert_eq!(ScrollContentPresenter::horizontal_offset(&scp), 50.0, "offset X within range");
    assert_eq!(ScrollContentPresenter::vertical_offset(&scp), 220.0, "offset Y clamps to extent - viewport");
    let offset = UIElement::layout_offset(&child);
    assert_eq!((offset.x, offset.y), (-50.0, -220.0), "child arranged at the negated offset");

    ScrollContentPresenter::set_horizontal_offset(&scp, f64::NAN);
    root.layout().expect("layout");
    assert_eq!(ScrollContentPresenter::horizontal_offset(&scp), 0.0, "NaN offset treated as 0");
    assert_eq!(UIElement::layout_offset(&child).x, 0.0, "NaN offset arranges at 0");
}

/// The presenter clips to its bounds unless `CanContentRenderOutsideBounds` is set
/// (`ScrollContentPresenter_Partial.cpp:2906-2958`; Uno `ScrollContentPresenter.Managed.cs:201`).
#[test]
fn scroll_content_presenter_clip() {
    let root = support::TestRoot::new(size(100.0, 80.0), 1.0);
    let child = Border::create();
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
    let scp = ScrollContentPresenter::create();
    set_bool(&scp, PROP_SCROLLCONTENTPRESENTER_CANHORIZONTALLYSCROLL, true);
    set_bool(&scp, PROP_SCROLLCONTENTPRESENTER_CANVERTICALLYSCROLL, true);
    ContentPresenter::set_content(&scp, Value::Object(child)).expect("Content");
    root.set_content(&scp);
    root.layout().expect("layout");
    assert!(
        UIElement::visual(&scp).clip().is_some(),
        "presenter clips to its bounds by default"
    );

    set_bool(&scp, PROP_SCROLLCONTENTPRESENTER_CANCONTENTRENDEROUTSIDEBOUNDS, true);
    root.layout().expect("layout");
    assert!(
        UIElement::visual(&scp).clip().is_none(),
        "CanContentRenderOutsideBounds removes the clip"
    );
}

/// `Given_TextBlock_TextScaling.When_ContentPresenter_IsTextScaleFactorEnabled_Default_Is_True`:
/// the generated `ContentPresenter.IsTextScaleFactorEnabled` default is true.
#[test]
fn when_content_presenter_is_text_scale_factor_enabled_default_is_true() {
    let presenter = ContentPresenter::create();
    assert!(
        matches!(
            presenter.get_value(PropertyIndex(
                uno_meta::tables::PROP_CONTENTPRESENTER_ISTEXTSCALEFACTORENABLED
            )),
            Value::Bool(true)
        ),
        "ContentPresenter.IsTextScaleFactorEnabled defaults to true"
    );
}

/// A code-built `ContentPresenter` draws its own chrome (Uno `ContentPresenter.OnBackgroundChanged`
/// / `UpdateBorderBrush` -> `BorderHelper` -> `BorderVisual`): `Background` fills inside the
/// `BorderThickness` ring, `BorderBrush` fills the ring, and `CornerRadius` rounds the corners.
#[test]
fn content_presenter_draws_background_and_border() {
    use uno_meta::tables::{
        PROP_CONTENTPRESENTER_BACKGROUND, PROP_CONTENTPRESENTER_BORDERBRUSH,
        PROP_CONTENTPRESENTER_BORDERTHICKNESS, PROP_CONTENTPRESENTER_CORNERRADIUS,
        PROP_SOLIDCOLORBRUSH_COLOR,
    };
    use uno_props::{SolidColorBrush, StructValue};
    use uno_types::{Color, CornerRadius};

    fn brush(r: u8, g: u8, b: u8) -> Strong<DependencyObject> {
        let brush = SolidColorBrush::create();
        brush
            .set_value(
                PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
                Value::Struct(StructValue::Color(Color { a: 255, r, g, b })),
            )
            .expect("Color");
        brush
    }

    let root = support::TestRoot::new(size(200.0, 200.0), 1.0);
    let presenter = ContentPresenter::create();
    support::set_f64(&presenter, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&presenter, PROP_FRAMEWORKELEMENT_HEIGHT, 60.0);
    support::set_enum(&presenter, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&presenter, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    presenter
        .set_value(PropertyIndex(PROP_CONTENTPRESENTER_BACKGROUND), Value::Object(brush(0, 0, 255)))
        .expect("Background");
    presenter
        .set_value(PropertyIndex(PROP_CONTENTPRESENTER_BORDERBRUSH), Value::Object(brush(255, 0, 0)))
        .expect("BorderBrush");
    support::set_thickness(
        &presenter,
        PROP_CONTENTPRESENTER_BORDERTHICKNESS,
        Thickness { left: 4.0, top: 4.0, right: 4.0, bottom: 4.0 },
    );
    presenter
        .set_value(
            PropertyIndex(PROP_CONTENTPRESENTER_CORNERRADIUS),
            Value::Struct(StructValue::CornerRadius(CornerRadius {
                top_left: 12.0,
                top_right: 12.0,
                bottom_right: 12.0,
                bottom_left: 12.0,
            })),
        )
        .expect("CornerRadius");
    let grid = Grid::create();
    support::append_child(&grid, &presenter);
    root.set_content(&grid);

    let factory = uno_gfx_skia::SkiaDrawingFactory::load_default().expect("load skia");
    let snapshot =
        uno_element::composition_target::frame(&root.content_root(), &factory, 0).expect("frame");
    let mut target = {
        use uno_gfx::DrawingFactory;
        factory.create_software_target(200, 200).expect("software target")
    };
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let pixels = target.read_pixels();
    let at = |x: usize, y: usize| -> [u8; 4] {
        let i = (y * 200 + x) * 4;
        pixels[i..i + 4].try_into().expect("pixel")
    };
    assert_eq!(at(50, 30), [0, 0, 255, 255], "Background fills the inside");
    assert_eq!(at(50, 1), [255, 0, 0, 255], "BorderBrush fills the top ring");
    assert_eq!(at(1, 30), [255, 0, 0, 255], "BorderBrush fills the left ring");
    assert_eq!(at(98, 30), [255, 0, 0, 255], "BorderBrush fills the right ring");
    assert_eq!(at(0, 0)[3], 0, "CornerRadius leaves the corner empty");
    assert_eq!(at(99, 59)[3], 0, "CornerRadius leaves the far corner empty");
}
