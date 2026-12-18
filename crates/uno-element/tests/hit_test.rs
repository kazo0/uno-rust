//! Hit-testing tests (TREE-07): code-built trees exercised through `VisualTreeHelper` and the
//! `hit_test` module, with no drawing backend (D-17: XAML-built upstream trees are rebuilt in
//! code).

mod support;

use uno_base::Strong;
use uno_element::{Border, Grid, VisualTreeHelper, hit_test_point, top_most_element_at};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_WIDTH,
};
use uno_props::{DependencyObject, SolidColorBrush, Value};
use uno_types::{Point, SizeF, Thickness};

fn brush() -> Strong<DependencyObject> {
    SolidColorBrush::create()
}

fn set_background(element: &DependencyObject, property: u32) {
    element
        .set_value(PropertyIndex(property), Value::Object(brush()))
        .expect("background brush");
}

fn margin(all: f64) -> Thickness {
    Thickness {
        left: all,
        top: all,
        right: all,
        bottom: all,
    }
}

/// Builds the tracer tree: a 200x200 Grid with a Margin-20 Border (Background set) holding a
/// 50x50 inner Border (Background set). Returns the root, the grid, the outer and the inner
/// border after layout.
fn nested_borders() -> (
    support::TestRoot,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
) {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    );
    let grid = Grid::create();
    let outer = Border::create();
    set_background(&outer, PROP_BORDER_BACKGROUND);
    support::set_thickness(&outer, PROP_FRAMEWORKELEMENT_MARGIN, margin(20.0));
    let inner = Border::create();
    set_background(&inner, PROP_BORDER_BACKGROUND);
    support::set_f64(&inner, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&inner, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    Border::set_child(&outer, Some(&inner)).expect("inner Border child");
    support::append_child(&grid, &outer);
    root.set_content(&grid);
    root.layout().expect("layout");
    (root, grid, outer, inner)
}

#[test]
fn tracer_nested_border_returns_inner_outer_grid() {
    let (root, grid, outer, inner) = nested_borders();
    let content_root = root.content_root();

    let hits = hit_test_point(&content_root, Point { x: 100.0, y: 100.0 }, false);
    let names: Vec<&str> = hits
        .iter()
        .map(|hit| {
            if hit.ptr_eq(&inner) {
                "inner"
            } else if hit.ptr_eq(&outer) {
                "outer"
            } else if hit.ptr_eq(&grid) {
                "grid"
            } else {
                "other"
            }
        })
        .collect();
    assert_eq!(names, vec!["inner", "outer", "grid"]);

    let via_helper =
        VisualTreeHelper::find_elements_in_host_coordinates_point(Point { x: 100.0, y: 100.0 }, &grid, false);
    assert_eq!(via_helper.len(), 3);
    assert!(via_helper[0].ptr_eq(&inner));
    assert!(via_helper[1].ptr_eq(&outer));
    assert!(via_helper[2].ptr_eq(&grid));

    let top = top_most_element_at(&content_root, Point { x: 100.0, y: 100.0 }).expect("top-most");
    assert!(top.ptr_eq(&inner));
}

#[test]
fn tracer_margin_area_passes_through_grid_without_background() {
    let (root, _grid, _outer, _inner) = nested_borders();
    let content_root = root.content_root();
    let hits = hit_test_point(&content_root, Point { x: 10.0, y: 10.0 }, false);
    assert!(hits.is_empty(), "a Grid with no Background is not hit in its margin");
}

#[test]
fn tracer_point_outside_root_returns_empty() {
    let (root, _grid, _outer, _inner) = nested_borders();
    let content_root = root.content_root();
    let hits = hit_test_point(&content_root, Point { x: 500.0, y: 500.0 }, false);
    assert!(hits.is_empty());
}
