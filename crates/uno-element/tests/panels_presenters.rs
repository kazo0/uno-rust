//! Viewbox and presenter layout tests (LAYT-02): oracle comparison at the four scales (D-02,
//! D-03) and the translated Uno suites (D-12).

mod support;

use std::collections::HashMap;

use uno_base::Strong;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_MAXHEIGHT,
    PROP_FRAMEWORKELEMENT_MINWIDTH, PROP_FRAMEWORKELEMENT_NAME, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_VIEWBOX_STRETCH, PROP_VIEWBOX_STRETCHDIRECTION,
};
use uno_props::{DependencyObject, Value};
use uno_types::{RectF, SizeF, Thickness};

use uno_element::{Border, Grid, Viewbox};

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
