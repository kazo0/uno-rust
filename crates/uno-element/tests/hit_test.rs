//! Hit-testing tests (TREE-07): code-built trees exercised through `VisualTreeHelper` and the
//! `hit_test` module, with no drawing backend (D-17: XAML-built upstream trees are rebuilt in
//! code).

mod support;

use uno_base::Strong;
use uno_element::{
    Border, ContentControl, Ellipse, GeometryCollections, Grid, Image, Path, PathFigure,
    PathGeometry, PathSegments, RectangleGeometry, RotateTransform, ScaleTransform, TextBlock,
    VisualTreeHelper, hit_test_point, top_most_element_at,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_CANVAS_ZINDEX, PROP_CONTROL_ISENABLED, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_WIDTH, PROP_IMAGE_SOURCE,
    PROP_PATHGEOMETRY_FILLRULE, PROP_SHAPE_FILL, PROP_SHAPE_STROKE, PROP_SHAPE_STROKETHICKNESS,
    PROP_TEXTBLOCK_TEXT, PROP_UIELEMENT_CLIP, PROP_UIELEMENT_ISHITTESTVISIBLE,
    PROP_UIELEMENT_RENDERTRANSFORM, PROP_UIELEMENT_RENDERTRANSFORMORIGIN, TYPE_POLYLINESEGMENT,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Point, Rect, SizeF, Thickness};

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

// ---------------------------------------------------------------------------------------------
// Task 2: shape geometry, panels, text and image content; transform, clip and z-order cases.
// ---------------------------------------------------------------------------------------------

fn window(width: f32, height: f32) -> support::TestRoot {
    support::TestRoot::new(SizeF { width, height }, 1.0)
}

fn border_with_background() -> Strong<DependencyObject> {
    let border = Border::create();
    set_background(&border, PROP_BORDER_BACKGROUND);
    border
}

fn set_brush(element: &DependencyObject, property: u32, brush: &Strong<DependencyObject>) {
    element
        .set_value(PropertyIndex(property), Value::Object(brush.clone()))
        .expect("brush property");
}

fn hits_at(root: &support::TestRoot, x: f64, y: f64) -> Vec<Strong<DependencyObject>> {
    hit_test_point(&root.content_root(), Point { x, y }, false)
}

fn contains(hits: &[Strong<DependencyObject>], element: &Strong<DependencyObject>) -> bool {
    hits.iter().any(|hit| hit.ptr_eq(element))
}

fn append_segment(figure: &DependencyObject, segment: Strong<DependencyObject>) {
    let segments = PathFigure::segments(figure).expect("segments");
    GeometryCollections::append(&segments, Value::Object(segment)).expect("append segment");
}

/// Two nested same-direction rectangles (outer 0..100, inner 25..75), the hole of
/// `Given_Path_FillRule.cs`.
fn nested_rectangle_path(fill_rule: i64) -> Strong<DependencyObject> {
    fn rect_figure(x0: f64, y0: f64, x1: f64, y1: f64) -> Strong<DependencyObject> {
        let figure = PathFigure::with(Point { x: x0, y: y0 }, true, true).expect("figure");
        append_segment(
            &figure,
            PathSegments::poly(TYPE_POLYLINESEGMENT, &[(x1, y0), (x1, y1), (x0, y1)]),
        );
        figure
    }
    let geometry = PathGeometry::create();
    let figures = PathGeometry::figures(&geometry).expect("figures");
    for figure in [
        rect_figure(0.0, 0.0, 100.0, 100.0),
        rect_figure(25.0, 25.0, 75.0, 75.0),
    ] {
        GeometryCollections::append(&figures, Value::Object(figure)).expect("append figure");
    }
    geometry
        .set_value(PropertyIndex(PROP_PATHGEOMETRY_FILLRULE), Value::Enum(fill_rule))
        .expect("FillRule");
    let path = Path::create();
    set_brush(&path, PROP_SHAPE_FILL, &brush());
    Path::set_data(&path, &geometry).expect("Path.Data");
    path
}

/// `When_Fill_Null_Or_Transparent_HitTesting` shape rule: an Ellipse 100x100 with a Fill is hit
/// at its centre and not at the bounding-box corner.
#[test]
fn ellipse_fill_centre_hit_and_corner_miss() {
    let root = window(100.0, 100.0);
    let ellipse = Ellipse::create();
    set_brush(&ellipse, PROP_SHAPE_FILL, &brush());
    root.set_content(&ellipse);
    root.layout().expect("layout");

    let centre = hits_at(&root, 50.0, 50.0);
    assert!(contains(&centre, &ellipse), "the filled centre is a hit");
    let corner = hits_at(&root, 2.0, 2.0);
    assert!(corner.is_empty(), "the bounding-box corner is outside the ellipse");
}

/// shape.cpp:1447-1513: a shape with no Fill is hit on its stroke only.
#[test]
fn ellipse_stroke_only_hits_outline_not_centre() {
    let root = window(100.0, 100.0);
    let ellipse = Ellipse::create();
    set_brush(&ellipse, PROP_SHAPE_STROKE, &brush());
    support::set_f64(&ellipse, PROP_SHAPE_STROKETHICKNESS, 10.0);
    root.set_content(&ellipse);
    root.layout().expect("layout");

    // Arrange insets the outline by half the stroke: centre (50,50), radii 45, top point (50,5).
    let outline = hits_at(&root, 50.0, 5.0);
    assert!(contains(&outline, &ellipse), "a point on the stroke outline is a hit");
    let centre = hits_at(&root, 50.0, 50.0);
    assert!(centre.is_empty(), "the interior of a stroke-only ellipse is a miss");
}

/// Given_Path_FillRule.cs: an EvenOdd path with a hole misses the hole; NonZero with
/// same-direction figures hits it.
#[test]
fn path_fill_rule_hole_even_odd_miss_and_non_zero_hit() {
    let even_odd_root = window(100.0, 100.0);
    let even_odd = nested_rectangle_path(0);
    even_odd_root.set_content(&even_odd);
    even_odd_root.layout().expect("layout");
    assert!(
        hits_at(&even_odd_root, 50.0, 50.0).is_empty(),
        "EvenOdd: the hole is a miss"
    );
    assert!(
        contains(&hits_at(&even_odd_root, 10.0, 10.0), &even_odd),
        "EvenOdd: the filled ring is a hit"
    );

    let non_zero_root = window(100.0, 100.0);
    let non_zero = nested_rectangle_path(1);
    non_zero_root.set_content(&non_zero);
    non_zero_root.layout().expect("layout");
    assert!(
        contains(&hits_at(&non_zero_root, 50.0, 50.0), &non_zero),
        "NonZero with same-direction figures: the hole is a hit"
    );
}

/// panel.cpp / Border.cpp HitTestLocalInternalImpl: a Panel with a null Background passes
/// through to what is behind it; with a Background it is hit.
#[test]
fn panel_null_background_passes_through_and_background_is_hit() {
    let root = window(100.0, 100.0);
    let backdrop = Grid::create();
    set_background(&backdrop, uno_meta::tables::PROP_PANEL_BACKGROUND);
    let panel = Grid::create();
    support::append_child(&backdrop, &panel);
    root.set_content(&backdrop);
    root.layout().expect("layout");

    let through = hits_at(&root, 50.0, 50.0);
    assert!(!contains(&through, &panel), "a null-Background Panel passes through");
    assert!(contains(&through, &backdrop), "the element behind it is hit");

    set_background(&panel, uno_meta::tables::PROP_PANEL_BACKGROUND);
    let blocked = hits_at(&root, 50.0, 50.0);
    assert!(contains(&blocked, &panel), "a Panel with a Background is hit");
    assert!(blocked[0].ptr_eq(&panel), "the Panel is in front of the backdrop");
}

/// A 45-degree RenderTransform about the centre: a point inside the rotated outline but
/// outside the unrotated box hits, and the reverse misses.
#[test]
fn rotated_element_hits_rotated_outline() {
    let root = window(100.0, 100.0);
    let element = border_with_background();
    let rotate = RotateTransform::create();
    RotateTransform::set_angle(&rotate, 45.0).expect("Angle");
    element
        .set_value(
            PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM),
            Value::Object(rotate),
        )
        .expect("RenderTransform");
    element
        .set_value(
            PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORMORIGIN),
            Value::Struct(StructValue::Point(Point { x: 0.5, y: 0.5 })),
        )
        .expect("RenderTransformOrigin");
    root.set_content(&element);
    root.layout().expect("layout");

    let inside_rotated = hits_at(&root, 50.0, -5.0);
    assert!(
        contains(&inside_rotated, &element),
        "a point above the unrotated box is inside the rotated diamond"
    );
    let inside_unrotated = hits_at(&root, 5.0, 5.0);
    assert!(
        !contains(&inside_unrotated, &element),
        "a point in the unrotated corner is outside the rotated diamond"
    );
}

/// A singular RenderTransform (ScaleX 0) never hits and never panics (T-05-01).
#[test]
fn zero_scale_never_hit() {
    let root = window(100.0, 100.0);
    let element = border_with_background();
    let scale = ScaleTransform::create();
    ScaleTransform::set_scale_x(&scale, 0.0).expect("ScaleX");
    ScaleTransform::set_scale_y(&scale, 1.0).expect("ScaleY");
    element
        .set_value(
            PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM),
            Value::Object(scale),
        )
        .expect("RenderTransform");
    root.set_content(&element);
    root.layout().expect("layout");

    assert!(hits_at(&root, 50.0, 50.0).is_empty(), "a zero-scaled element is never hit");
    assert!(hits_at(&root, 0.0, 50.0).is_empty());
}

/// UIElement.Clip: a parent clipped to a 10x10 rectangle hides its child outside the clip.
#[test]
fn clip_hides_child_outside_clip() {
    let root = window(100.0, 100.0);
    let parent = Grid::create();
    set_background(&parent, uno_meta::tables::PROP_PANEL_BACKGROUND);
    let clip = RectangleGeometry::create();
    RectangleGeometry::set_rect(
        &clip,
        Rect {
            x: 0.0,
            y: 0.0,
            width: 10.0,
            height: 10.0,
        },
    )
    .expect("Rect");
    parent
        .set_value(PropertyIndex(PROP_UIELEMENT_CLIP), Value::Object(clip))
        .expect("Clip");
    let child = border_with_background();
    support::append_child(&parent, &child);
    root.set_content(&parent);
    root.layout().expect("layout");

    assert!(
        hits_at(&root, 50.0, 50.0).is_empty(),
        "a point outside the parent Clip misses the child"
    );
    let inside = hits_at(&root, 5.0, 5.0);
    assert!(contains(&inside, &child), "a point inside the Clip hits the child");
    assert!(contains(&inside, &parent));
}

/// Two overlapping siblings: the later child renders on top and is reported first.
#[test]
fn overlapping_siblings_later_is_first() {
    let root = window(100.0, 100.0);
    let grid = Grid::create();
    let earlier = border_with_background();
    let later = border_with_background();
    support::append_child(&grid, &earlier);
    support::append_child(&grid, &later);
    root.set_content(&grid);
    root.layout().expect("layout");

    let hits = hits_at(&root, 50.0, 50.0);
    assert!(hits[0].ptr_eq(&later), "the later sibling is top-most");
    assert!(hits[1].ptr_eq(&earlier), "the earlier sibling follows");
}

/// Canvas.ZIndex raises the earlier sibling above the later one (GetChildrenInRenderOrder).
#[test]
fn z_index_raises_earlier_sibling() {
    let root = window(100.0, 100.0);
    let grid = Grid::create();
    let earlier = border_with_background();
    let later = border_with_background();
    earlier
        .set_value(PropertyIndex(PROP_CANVAS_ZINDEX), Value::I32(1))
        .expect("Canvas.ZIndex");
    support::append_child(&grid, &earlier);
    support::append_child(&grid, &later);
    root.set_content(&grid);
    root.layout().expect("layout");

    let hits = hits_at(&root, 50.0, 50.0);
    assert!(hits[0].ptr_eq(&earlier), "the higher ZIndex sibling is top-most");
    assert!(hits[1].ptr_eq(&later));
}

/// IsHitTestVisible=false on an ancestor hides the whole subtree.
#[test]
fn is_hit_test_visible_false_ancestor_hides_descendants() {
    let root = window(100.0, 100.0);
    let outer = border_with_background();
    let inner = border_with_background();
    Border::set_child(&outer, Some(&inner)).expect("child");
    outer
        .set_value(PropertyIndex(PROP_UIELEMENT_ISHITTESTVISIBLE), Value::Bool(false))
        .expect("IsHitTestVisible");
    root.set_content(&outer);
    root.layout().expect("layout");

    assert!(hits_at(&root, 50.0, 50.0).is_empty(), "the subtree is collapsed for hit testing");
    outer
        .set_value(PropertyIndex(PROP_UIELEMENT_ISHITTESTVISIBLE), Value::Bool(true))
        .expect("IsHitTestVisible");
    let hits = hits_at(&root, 50.0, 50.0);
    assert!(contains(&hits, &inner), "the descendant recovers when visible again");
}

/// Visibility=Collapsed on an ancestor hides the whole subtree.
#[test]
fn collapsed_ancestor_hides_descendants() {
    let root = window(100.0, 100.0);
    let outer = border_with_background();
    let inner = border_with_background();
    Border::set_child(&outer, Some(&inner)).expect("child");
    support::set_visibility(&outer, false);
    root.set_content(&outer);
    root.layout().expect("layout");

    assert!(hits_at(&root, 50.0, 50.0).is_empty());
}

/// A disabled Control ancestor hides its descendants (IsEnabledAndVisibleForHitTest).
#[test]
fn disabled_control_ancestor_hides_descendants() {
    let root = window(100.0, 100.0);
    let grid = Grid::create();
    let control = ContentControl::create();
    let child = border_with_background();
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&child, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    ContentControl::set_content(&control, Value::Object(child.clone())).expect("Content");
    control
        .set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(false))
        .expect("IsEnabled");
    support::append_child(&grid, &control);
    root.set_content(&grid);
    root.layout().expect("layout");

    assert!(
        hits_at(&root, 50.0, 50.0).is_empty(),
        "a disabled Control and its subtree are never hit"
    );
    control
        .set_value(PropertyIndex(PROP_CONTROL_ISENABLED), Value::Bool(true))
        .expect("IsEnabled");
    let hits = hits_at(&root, 50.0, 50.0);
    assert!(contains(&hits, &child), "the descendant is hit once the Control is enabled");
}

/// CTextBlock::HitTestLocalInternal: the arranged box of a TextBlock is hit.
#[test]
fn text_block_arranged_box_is_hit() {
    let root = window(100.0, 100.0);
    let block = TextBlock::create();
    block
        .set_value(
            PropertyIndex(PROP_TEXTBLOCK_TEXT),
            Value::Str("Hello".into()),
        )
        .expect("Text");
    support::set_f64(&block, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&block, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    root.set_content(&block);
    root.layout().expect("layout");

    let hits = hits_at(&root, 50.0, 50.0);
    assert!(contains(&hits, &block), "the TextBlock box is hit");
    assert!(hits_at(&root, 150.0, 50.0).is_empty());
}

/// Image content hit test: the arranged box is hit when a Source is set.
#[test]
fn image_arranged_box_with_source_is_hit() {
    let root = window(100.0, 100.0);
    let image = Image::create();
    support::set_f64(&image, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&image, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    root.set_content(&image);
    root.layout().expect("layout");
    assert!(
        hits_at(&root, 50.0, 50.0).is_empty(),
        "an Image with no Source is not hit"
    );

    let source = uno_imaging::BitmapImage::create();
    image
        .set_value(PropertyIndex(PROP_IMAGE_SOURCE), Value::Object(source))
        .expect("Source");
    root.layout().expect("layout");
    let hits = hits_at(&root, 50.0, 50.0);
    assert!(contains(&hits, &image), "the Image box is hit once a Source is set");
}
