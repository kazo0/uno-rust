//! Hit-testing tests (TREE-07): code-built trees exercised through `VisualTreeHelper` and the
//! `hit_test` module, with no drawing backend (D-17: XAML-built upstream trees are rebuilt in
//! code).

mod support;

use uno_base::Strong;
use uno_element::{
    Border, ColumnDefinition, ColumnDefinitionCollection, ContentControl, Ellipse, EllipseGeometry,
    GeometryCollections, GeometryGroup, Grid, Image, Line, Path, PathFigure, PathGeometry,
    PathSegments, PointCollection, Polygon, Polyline, Rectangle, RectangleGeometry,
    RotateTransform, RowDefinition, RowDefinitionCollection, ScaleTransform, StackPanel,
    TextBlock, TranslateTransform, UIElement, VisualTreeHelper, hit_test_point,
    top_most_element_at,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_CANVAS_ZINDEX, PROP_COLUMNDEFINITION_WIDTH,
    PROP_CONTROL_ISENABLED, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_GRID_COLUMN, PROP_GRID_ROW, PROP_GRID_ROWSPACING,
    PROP_IMAGE_SOURCE, PROP_LINE_X1, PROP_LINE_X2, PROP_LINE_Y1, PROP_LINE_Y2, PROP_PANEL_BACKGROUND,
    PROP_PATHGEOMETRY_FILLRULE, PROP_POLYGON_POINTS, PROP_POLYLINE_POINTS,
    PROP_ROWDEFINITION_HEIGHT, PROP_SHAPE_FILL, PROP_SHAPE_STROKE, PROP_SHAPE_STROKETHICKNESS,
    PROP_STACKPANEL_PADDING, PROP_STACKPANEL_SPACING, PROP_TEXTBLOCK_TEXT, PROP_UIELEMENT_CLIP,
    PROP_UIELEMENT_ISHITTESTVISIBLE, PROP_UIELEMENT_RENDERTRANSFORM,
    PROP_UIELEMENT_RENDERTRANSFORMORIGIN, TYPE_POLYLINESEGMENT,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{GridLength, GridUnitType, Point, Rect, SizeF, Thickness};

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

/// A ScrollContentPresenter takes the pointer anywhere in its viewport, even with no
/// background (Uno `ScrollContentPresenter.HitTest`, ScrollContentPresenter.Managed.cs:234-237),
/// but only inside its bounds: Uno calls `HitTest` only for points inside the element, so a
/// point above a later presenter reaches the earlier sibling (08-39 H2).
#[test]
fn scroll_content_presenter_not_hit_outside_bounds() {
    let root = window(100.0, 100.0);
    let stack = StackPanel::create();
    let above = border_with_background();
    support::set_f64(&above, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    let presenter = uno_element::ScrollContentPresenter::create();
    support::set_f64(&presenter, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    support::append_child(&stack, &above);
    support::append_child(&stack, &presenter);
    root.set_content(&stack);
    root.layout().expect("layout");

    let outside = hits_at(&root, 50.0, 25.0);
    assert!(!contains(&outside, &presenter), "a point above the presenter misses it");
    assert!(outside[0].ptr_eq(&above), "the element under the point is hit");

    let inside = hits_at(&root, 50.0, 75.0);
    assert!(inside[0].ptr_eq(&presenter), "empty viewport space hits the presenter");
}

/// Given_Border.When_Border_CornerRadius_HitTesting (Skia). A child can receive a press
/// through the inner curve, but the outer curve clips the entire subtree.
#[test]
fn when_border_corner_radius_hit_testing() {
    use std::cell::Cell;
    use std::ffi::c_void;
    use uno_element::{EventIndex, RoutedEventArgs, window_input};
    use uno_host::input_event::{
        InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_LEFT_BUTTON,
        UNO_INPUT_FLAG_PRIMARY,
    };
    use uno_meta::tables::{
        EVENT_UIELEMENT_POINTERPRESSED, PROP_BORDER_BORDERBRUSH, PROP_BORDER_BORDERTHICKNESS, PROP_BORDER_CORNERRADIUS,
    };
    use uno_types::CornerRadius;

    const BORDER: usize = 0;
    const RECTANGLE: usize = 1;
    const GRID: usize = 2;
    thread_local! {
        static PRESSES: Cell<[usize; 3]> = const { Cell::new([0; 3]) };
    }
    extern "C" fn pressed(ctx: *mut c_void, _: &DependencyObject, args: &mut RoutedEventArgs) {
        let index = ctx as usize;
        let mut counts = PRESSES.get();
        counts[index] += 1;
        PRESSES.set(counts);
        if index != GRID {
            args.set_handled(true);
        }
    }
    let listen = |element: &Strong<DependencyObject>, index: usize| {
        UIElement::add_handler(
            element,
            EventIndex(EVENT_UIELEMENT_POINTERPRESSED),
            pressed,
            index as *mut c_void,
            None,
            false,
        );
    };

    for (child, background) in [(true, true), (false, true), (false, false)] {
        PRESSES.set([0; 3]);
        let root = window(150.0, 150.0);
        let grid = Grid::create();
        if background {
            set_brush(&grid, PROP_PANEL_BACKGROUND, &SolidColorBrush::from_string("#00000000").unwrap());
        }
        listen(&grid, GRID);
        let border = Border::create();
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 150.0);
        support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 150.0);
        support::set_thickness(&border, PROP_BORDER_BORDERTHICKNESS, margin(20.0));
        border
            .set_value(
                PropertyIndex(PROP_BORDER_CORNERRADIUS),
                Value::Struct(StructValue::CornerRadius(CornerRadius {
                    top_left: 50.0,
                    top_right: 50.0,
                    bottom_left: 50.0,
                    bottom_right: 50.0,
                })),
            )
            .unwrap();
        set_brush(&border, PROP_BORDER_BORDERBRUSH, &SolidColorBrush::from_string("#FFFF0000").unwrap());
        listen(&border, BORDER);
        if child {
            let rectangle = Rectangle::create();
            support::set_f64(&rectangle, PROP_FRAMEWORKELEMENT_WIDTH, 150.0);
            support::set_f64(&rectangle, PROP_FRAMEWORKELEMENT_HEIGHT, 150.0);
            set_brush(&rectangle, PROP_SHAPE_FILL, &SolidColorBrush::from_string("#FF008000").unwrap());
            listen(&rectangle, RECTANGLE);
            Border::set_child(&border, Some(&rectangle)).unwrap();
        }
        support::append_child(&grid, &border);
        root.set_content(&grid);
        root.layout().unwrap();

        let mut expected = [0; 3];
        assert_eq!(PRESSES.get(), expected);
        let outside = background.then_some(GRID);
        let inner_curve = Some(if child { RECTANGLE } else { BORDER });
        let inside = if child { Some(RECTANGLE) } else { outside };
        let mut time = 0;
        for (target, points) in [
            (
                outside,
                &[(12, 11), (7, 21), (7, 127), (19, 138), (9, 143), (125, 144), (140, 134), (145, 27), (134, 13)][..],
            ),
            (Some(BORDER), &[(140, 77), (122, 135), (74, 143), (19, 125), (10, 80), (24, 18)]),
            (inner_curve, &[(24, 25), (21, 125), (122, 126), (121, 22), (29, 123), (118, 123), (117, 29), (27, 33)]),
            (inside, &[(35, 39), (33, 112), (73, 126), (113, 119), (127, 73), (116, 37), (74, 26), (33, 35)]),
        ] {
            for &(x, y) in points {
                let host = absolute_point(&grid, x.into(), y.into());
                for kind in [InputKind::PointerMove, InputKind::PointerDown, InputKind::PointerUp] {
                    time += 1_000_000;
                    let mut flags = UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY;
                    if kind == InputKind::PointerDown {
                        flags |= UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
                    }
                    let event = support::pointer_event(kind, 1, PointerDeviceKind::Mouse, host.x, host.y, time);
                    window_input(&root.content_root(), &event.with_flags(flags)).unwrap();
                }
                if let Some(index) = target {
                    expected[index] += 1;
                }
                assert_eq!(PRESSES.get(), expected, "({x}, {y}), child={child}, background={background}");
            }
        }
    }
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

// ---------------------------------------------------------------------------------------------
// Ported upstream tests (D-17): trees built from XAML in Uno are built in code here.
// ---------------------------------------------------------------------------------------------

/// A point in `element`'s local coordinates mapped to host coordinates (`TransformToVisual(null)`).
fn absolute_point(element: &Strong<DependencyObject>, x: f64, y: f64) -> Point {
    let matrix = UIElement::transform_to_visual(element, None);
    Point {
        x: matrix.m11 * x + matrix.m21 * y + matrix.offset_x,
        y: matrix.m12 * x + matrix.m22 * y + matrix.offset_y,
    }
}

fn set_attached(child: &DependencyObject, property: u32, value: i32) {
    child
        .set_value(PropertyIndex(property), Value::I32(value))
        .expect("attached property");
}

fn set_grid_length(element: &DependencyObject, property: u32, value: f64, unit: GridUnitType) {
    element
        .set_value(
            PropertyIndex(property),
            Value::Struct(StructValue::GridLength(GridLength { value, unit })),
        )
        .expect("GridLength property");
}

/// Given_VisualTreeHelper.cs `Nested_Setup_HitTest`: three nested Borders with right/bottom
/// alignment; the point at the inner Border's centre finds it through
/// `FindElementsInHostCoordinates(..., includeAllElements: true)`.
#[test]
fn nested_setup_hit_test() {
    let root = window(300.0, 300.0);
    let setup = border_with_background();
    support::set_f64(&setup, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&setup, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    let wrapper = border_with_background();
    support::set_f64(&wrapper, PROP_FRAMEWORKELEMENT_WIDTH, 10.0);
    support::set_f64(&wrapper, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
    support::set_enum(&wrapper, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 2);
    support::set_enum(&wrapper, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 2);
    let sut = border_with_background();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 10.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
    Border::set_child(&wrapper, Some(&sut)).expect("sut child");
    Border::set_child(&setup, Some(&wrapper)).expect("wrapper child");
    root.set_content(&setup);
    root.layout().expect("layout");

    let point = absolute_point(&sut, 5.0, 5.0);
    let matches = VisualTreeHelper::find_elements_in_host_coordinates_point(point, &setup, true);
    assert!(
        contains(&matches, &sut),
        "Expected to find the element in the FindElementsInHostCoordinates results"
    );
}

/// Given_VisualTreeHelper.cs `When_HitTestTranslatedElement`: a RenderTransform translation
/// moves the hit region of the transformed Border and its nested child.
#[test]
fn when_hit_test_translated_element() {
    let root = window(512.0, 512.0);
    let outer = border_with_background();
    support::set_f64(&outer, PROP_FRAMEWORKELEMENT_WIDTH, 512.0);
    support::set_f64(&outer, PROP_FRAMEWORKELEMENT_HEIGHT, 512.0);
    support::set_enum(&outer, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&outer, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    let transformed = border_with_background();
    support::set_f64(&transformed, PROP_FRAMEWORKELEMENT_WIDTH, 128.0);
    support::set_f64(&transformed, PROP_FRAMEWORKELEMENT_HEIGHT, 128.0);
    let translate = TranslateTransform::create();
    TranslateTransform::set_x(&translate, 128.0).expect("X");
    TranslateTransform::set_y(&translate, 128.0).expect("Y");
    transformed
        .set_value(
            PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM),
            Value::Object(translate),
        )
        .expect("RenderTransform");
    let nested = border_with_background();
    support::set_f64(&nested, PROP_FRAMEWORKELEMENT_WIDTH, 64.0);
    support::set_f64(&nested, PROP_FRAMEWORKELEMENT_HEIGHT, 64.0);
    Border::set_child(&transformed, Some(&nested)).expect("nested child");
    Border::set_child(&outer, Some(&transformed)).expect("transformed child");
    root.set_content(&outer);
    root.layout().expect("layout");

    let origin = absolute_point(&outer, 0.0, 0.0);
    let hit = |dx: f64, dy: f64| {
        top_most_element_at(
            &root.content_root(),
            Point {
                x: origin.x + dx,
                y: origin.y + dy,
            },
        )
        .expect("a hit")
    };
    assert!(hit(256.0, 256.0).ptr_eq(&outer), "Root");
    assert!(hit(256.0 + 65.0, 256.0 + 65.0).ptr_eq(&transformed), "Transformed");
    assert!(hit(256.0 + 128.0, 256.0 + 128.0).ptr_eq(&nested), "Nested");
}

/// Given_VisualTreeHelper.cs `When_HitTestScaledElement`: a ScaleTransform 2x about the
/// centre doubles the transformed Border's hit region.
#[test]
fn when_hit_test_scaled_element() {
    let root = window(512.0, 512.0);
    let outer = border_with_background();
    support::set_f64(&outer, PROP_FRAMEWORKELEMENT_WIDTH, 512.0);
    support::set_f64(&outer, PROP_FRAMEWORKELEMENT_HEIGHT, 512.0);
    support::set_enum(&outer, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&outer, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    let transformed = border_with_background();
    support::set_f64(&transformed, PROP_FRAMEWORKELEMENT_WIDTH, 128.0);
    support::set_f64(&transformed, PROP_FRAMEWORKELEMENT_HEIGHT, 128.0);
    let scale = ScaleTransform::create();
    ScaleTransform::set_scale_x(&scale, 2.0).expect("ScaleX");
    ScaleTransform::set_scale_y(&scale, 2.0).expect("ScaleY");
    transformed
        .set_value(
            PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM),
            Value::Object(scale),
        )
        .expect("RenderTransform");
    transformed
        .set_value(
            PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORMORIGIN),
            Value::Struct(StructValue::Point(Point { x: 0.5, y: 0.5 })),
        )
        .expect("RenderTransformOrigin");
    let nested = border_with_background();
    support::set_f64(&nested, PROP_FRAMEWORKELEMENT_WIDTH, 64.0);
    support::set_f64(&nested, PROP_FRAMEWORKELEMENT_HEIGHT, 64.0);
    Border::set_child(&transformed, Some(&nested)).expect("nested child");
    Border::set_child(&outer, Some(&transformed)).expect("transformed child");
    root.set_content(&outer);
    root.layout().expect("layout");

    let origin = absolute_point(&outer, 0.0, 0.0);
    let hit = |dx: f64, dy: f64| {
        top_most_element_at(
            &root.content_root(),
            Point {
                x: origin.x + dx,
                y: origin.y + dy,
            },
        )
        .expect("a hit")
    };
    assert!(hit(128.0 - 5.0, 128.0 - 5.0).ptr_eq(&outer), "Root");
    assert!(hit(128.0 + 5.0, 128.0 + 5.0).ptr_eq(&transformed), "Transformed");
    assert!(hit(256.0 - 60.0, 256.0 - 60.0).ptr_eq(&nested), "Nested");
}

/// When_Shape.cs `When_Fill_Null_Or_Transparent_HitTesting`: a null-Fill interior is not hit,
/// a transparent Fill is hit, and a stroke-only shape is hit on its stroke.
#[test]
fn when_fill_null_or_transparent_hit_testing() {
    let root = window(300.0, 300.0);
    let stack = StackPanel::create();
    set_background(&stack, PROP_PANEL_BACKGROUND);
    support::set_f64(&stack, PROP_STACKPANEL_SPACING, 20.0);
    support::set_thickness(
        &stack,
        PROP_STACKPANEL_PADDING,
        Thickness {
            left: 20.0,
            top: 20.0,
            right: 20.0,
            bottom: 20.0,
        },
    );
    let no_fill_no_stroke = Rectangle::create();
    support::set_f64(&no_fill_no_stroke, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    support::set_f64(&no_fill_no_stroke, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    let transparent_fill = Rectangle::create();
    support::set_f64(&transparent_fill, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    support::set_f64(&transparent_fill, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    set_brush(&transparent_fill, PROP_SHAPE_FILL, &brush());
    let stroke_only = Rectangle::create();
    support::set_f64(&stroke_only, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    support::set_f64(&stroke_only, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    set_brush(&stroke_only, PROP_SHAPE_STROKE, &brush());
    support::set_f64(&stroke_only, PROP_SHAPE_STROKETHICKNESS, 2.0);
    support::append_child(&stack, &no_fill_no_stroke);
    support::append_child(&stack, &transparent_fill);
    support::append_child(&stack, &stroke_only);
    root.set_content(&stack);
    root.layout().expect("layout");

    let hit = |point: Point| top_most_element_at(&root.content_root(), point).expect("a hit");
    let centre = |element: &Strong<DependencyObject>| absolute_point(element, 20.0, 20.0);
    let top_edge = |element: &Strong<DependencyObject>| absolute_point(element, 20.0, 1.0);

    assert!(
        hit(centre(&no_fill_no_stroke)).ptr_eq(&stack),
        "a null-Fill interior must not be hit"
    );
    assert!(hit(centre(&transparent_fill)).ptr_eq(&transparent_fill));
    assert!(
        hit(centre(&stroke_only)).ptr_eq(&stack),
        "a null Fill interior must not be hit"
    );
    assert!(
        hit(top_edge(&stroke_only)).ptr_eq(&stroke_only),
        "the stroke itself must be hit"
    );
}

/// When_Shape.cs `When_Shapes_HitTesting`: the point-to-target map for the 12-shape Grid
/// (Rectangle, Ellipse, Line, Path, Polygon, Polyline: filled and unfilled).
#[test]
fn when_shapes_hit_testing() {
    let root = window(400.0, 400.0);
    let grid = Grid::create();
    set_background(&grid, PROP_PANEL_BACKGROUND);
    support::set_f64(&grid, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_enum(&grid, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&grid, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    support::set_f64(&grid, PROP_GRID_ROWSPACING, 10.0);
    let columns = Grid::column_definitions(&grid);
    for _ in 0..2 {
        let definition = ColumnDefinition::create();
        set_grid_length(&definition, PROP_COLUMNDEFINITION_WIDTH, 1.0, GridUnitType::Star);
        ColumnDefinitionCollection::append(&columns, Value::Object(definition)).expect("column");
    }
    let rows = Grid::row_definitions(&grid);
    for _ in 0..6 {
        let definition = RowDefinition::create();
        set_grid_length(&definition, PROP_ROWDEFINITION_HEIGHT, 1.0, GridUnitType::Auto);
        RowDefinitionCollection::append(&rows, Value::Object(definition)).expect("row");
    }

    let mut shapes: Vec<(&str, Strong<DependencyObject>)> = Vec::new();
    let mut place = |name: &'static str,
                     shape: Strong<DependencyObject>,
                     row: i32,
                     column: i32| {
        support::set_f64(&shape, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
        support::set_f64(&shape, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
        set_attached(&shape, PROP_GRID_ROW, row);
        set_attached(&shape, PROP_GRID_COLUMN, column);
        support::append_child(&grid, &shape);
        shapes.push((name, shape));
    };

    let rectangle_filled = Rectangle::create();
    set_brush(&rectangle_filled, PROP_SHAPE_FILL, &brush());
    set_brush(&rectangle_filled, PROP_SHAPE_STROKE, &brush());
    support::set_f64(&rectangle_filled, PROP_SHAPE_STROKETHICKNESS, 6.0);
    place("RectangleFilled", rectangle_filled, 0, 0);

    let rectangle_unfilled = Rectangle::create();
    set_brush(&rectangle_unfilled, PROP_SHAPE_STROKE, &brush());
    support::set_f64(&rectangle_unfilled, PROP_SHAPE_STROKETHICKNESS, 6.0);
    place("RectangleUnfilled", rectangle_unfilled, 0, 1);

    let ellipse_filled = Ellipse::create();
    set_brush(&ellipse_filled, PROP_SHAPE_FILL, &brush());
    set_brush(&ellipse_filled, PROP_SHAPE_STROKE, &brush());
    support::set_f64(&ellipse_filled, PROP_SHAPE_STROKETHICKNESS, 6.0);
    place("EllipseFilled", ellipse_filled, 1, 0);

    let ellipse_unfilled = Ellipse::create();
    set_brush(&ellipse_unfilled, PROP_SHAPE_STROKE, &brush());
    support::set_f64(&ellipse_unfilled, PROP_SHAPE_STROKETHICKNESS, 6.0);
    place("EllipseUnfilled", ellipse_unfilled, 1, 1);

    let line_filled = Line::create();
    set_brush(&line_filled, PROP_SHAPE_STROKE, &brush());
    support::set_f64(&line_filled, PROP_SHAPE_STROKETHICKNESS, 20.0);
    support::set_f64(&line_filled, PROP_LINE_X1, 0.0);
    support::set_f64(&line_filled, PROP_LINE_Y1, 0.0);
    support::set_f64(&line_filled, PROP_LINE_X2, 50.0);
    support::set_f64(&line_filled, PROP_LINE_Y2, 50.0);
    place("LineFilled", line_filled, 2, 0);

    let line_unfilled = Line::create();
    support::set_f64(&line_unfilled, PROP_SHAPE_STROKETHICKNESS, 20.0);
    support::set_f64(&line_unfilled, PROP_LINE_X1, 0.0);
    support::set_f64(&line_unfilled, PROP_LINE_Y1, 0.0);
    support::set_f64(&line_unfilled, PROP_LINE_X2, 50.0);
    support::set_f64(&line_unfilled, PROP_LINE_Y2, 50.0);
    place("LineUnfilled", line_unfilled, 2, 1);

    let path_geometry = || {
        let group = GeometryGroup::create();
        let children = GeometryGroup::children(&group).expect("children");
        let circle = EllipseGeometry::with(Point { x: 50.0, y: 50.0 }, 50.0, 50.0).expect("circle");
        GeometryCollections::append(&children, Value::Object(circle)).expect("append circle");
        group
    };
    let path_filled = Path::create();
    set_brush(&path_filled, PROP_SHAPE_FILL, &brush());
    set_brush(&path_filled, PROP_SHAPE_STROKE, &brush());
    support::set_f64(&path_filled, PROP_SHAPE_STROKETHICKNESS, 6.0);
    Path::set_data(&path_filled, &path_geometry()).expect("Data");
    place("PathFilled", path_filled, 3, 0);

    let path_unfilled = Path::create();
    set_brush(&path_unfilled, PROP_SHAPE_STROKE, &brush());
    support::set_f64(&path_unfilled, PROP_SHAPE_STROKETHICKNESS, 6.0);
    Path::set_data(&path_unfilled, &path_geometry()).expect("Data");
    place("PathUnfilled", path_unfilled, 3, 1);

    let triangle = || {
        PointCollection::from_points(&[(0.0, 0.0), (0.0, 50.0), (50.0, 50.0)])
    };
    let polygon_filled = Polygon::create();
    set_brush(&polygon_filled, PROP_SHAPE_FILL, &brush());
    set_brush(&polygon_filled, PROP_SHAPE_STROKE, &brush());
    support::set_f64(&polygon_filled, PROP_SHAPE_STROKETHICKNESS, 6.0);
    polygon_filled
        .set_value(PropertyIndex(PROP_POLYGON_POINTS), Value::Object(triangle()))
        .expect("Points");
    place("PolygonFilled", polygon_filled, 4, 0);

    let polygon_unfilled = Polygon::create();
    set_brush(&polygon_unfilled, PROP_SHAPE_STROKE, &brush());
    support::set_f64(&polygon_unfilled, PROP_SHAPE_STROKETHICKNESS, 6.0);
    polygon_unfilled
        .set_value(PropertyIndex(PROP_POLYGON_POINTS), Value::Object(triangle()))
        .expect("Points");
    place("PolygonUnfilled", polygon_unfilled, 4, 1);

    let polyline_filled = Polyline::create();
    set_brush(&polyline_filled, PROP_SHAPE_FILL, &brush());
    set_brush(&polyline_filled, PROP_SHAPE_STROKE, &brush());
    support::set_f64(&polyline_filled, PROP_SHAPE_STROKETHICKNESS, 6.0);
    polyline_filled
        .set_value(PropertyIndex(PROP_POLYLINE_POINTS), Value::Object(triangle()))
        .expect("Points");
    place("PolylineFilled", polyline_filled, 5, 0);

    let polyline_unfilled = Polyline::create();
    set_brush(&polyline_unfilled, PROP_SHAPE_STROKE, &brush());
    support::set_f64(&polyline_unfilled, PROP_SHAPE_STROKETHICKNESS, 6.0);
    polyline_unfilled
        .set_value(PropertyIndex(PROP_POLYLINE_POINTS), Value::Object(triangle()))
        .expect("Points");
    place("PolylineUnfilled", polyline_unfilled, 5, 1);

    root.set_content(&grid);
    root.layout().expect("layout");
    // Points are relative to the root Grid; the expected name is the top-most element.
    let point_to_target: &[(f64, f64, &str)] = &[
        (48.0, 32.0, "RectangleFilled"),
        (31.0, 27.0, "RectangleFilled"),
        (50.0, 3.0, "RectangleFilled"),
        (74.0, 25.0, "RectangleFilled"),
        (58.0, 45.0, "RectangleFilled"),
        (77.0, 25.0, "Root"),
        (130.0, 30.0, "RectangleUnfilled"),
        (150.0, 3.0, "RectangleUnfilled"),
        (172.0, 27.0, "RectangleUnfilled"),
        (150.0, 47.0, "RectangleUnfilled"),
        (150.0, 29.0, "Root"),
        (50.0, 85.0, "EllipseFilled"),
        (28.0, 91.0, "EllipseFilled"),
        (59.0, 105.0, "EllipseFilled"),
        (47.0, 90.0, "EllipseFilled"),
        (65.0, 107.0, "Root"),
        (30.0, 102.0, "Root"),
        (128.0, 91.0, "EllipseUnfilled"),
        (159.0, 105.0, "EllipseUnfilled"),
        (150.0, 85.0, "Root"),
        (147.0, 90.0, "Root"),
        (165.0, 107.0, "Root"),
        (130.0, 102.0, "Root"),
        (51.0, 155.0, "LineFilled"),
        (42.0, 130.0, "LineFilled"),
        (35.0, 157.0, "Root"),
        (60.0, 134.0, "Root"),
        (151.0, 155.0, "Root"),
        (142.0, 130.0, "Root"),
        (135.0, 157.0, "Root"),
        (160.0, 134.0, "Root"),
        (31.0, 209.0, "PathFilled"),
        (49.0, 186.0, "PathFilled"),
        (49.0, 219.0, "PathFilled"),
        (67.0, 210.0, "PathFilled"),
        (65.0, 223.0, "PathFilled"),
        (31.0, 189.0, "Root"),
        (131.0, 209.0, "PathUnfilled"),
        (149.0, 186.0, "PathUnfilled"),
        (149.0, 219.0, "Root"),
        (167.0, 210.0, "Root"),
        (165.0, 223.0, "Root"),
        (131.0, 189.0, "Root"),
        (26.0, 271.0, "PolygonFilled"),
        (45.0, 288.0, "PolygonFilled"),
        (39.0, 256.0, "PolygonFilled"),
        (62.0, 278.0, "PolygonFilled"),
        (36.0, 270.0, "PolygonFilled"),
        (50.0, 282.0, "PolygonFilled"),
        (60.0, 258.0, "Root"),
        (126.0, 271.0, "PolygonUnfilled"),
        (145.0, 288.0, "PolygonUnfilled"),
        (139.0, 256.0, "PolygonUnfilled"),
        (162.0, 278.0, "PolygonUnfilled"),
        (136.0, 270.0, "Root"),
        (150.0, 282.0, "Root"),
        (160.0, 258.0, "Root"),
        (27.0, 326.0, "PolylineFilled"),
        (51.0, 349.0, "PolylineFilled"),
        (35.0, 326.0, "PolylineFilled"),
        (49.0, 339.0, "PolylineFilled"),
        (63.0, 327.0, "Root"),
        (54.0, 315.0, "Root"),
        (127.0, 326.0, "PolylineUnfilled"),
        (151.0, 349.0, "PolylineUnfilled"),
        (135.0, 326.0, "Root"),
        (149.0, 339.0, "Root"),
        (163.0, 327.0, "Root"),
        (154.0, 315.0, "Root"),
    ];

    for &(x, y, expected) in point_to_target {
        let host = absolute_point(&grid, x, y);
        let top = top_most_element_at(&root.content_root(), host).expect("a hit");
        let matched = if expected == "Root" {
            top.ptr_eq(&grid)
        } else {
            shapes
                .iter()
                .find(|(name, _)| *name == expected)
                .is_some_and(|(_, shape)| top.ptr_eq(shape))
        };
        let actual = if top.ptr_eq(&grid) {
            "Root"
        } else {
            shapes
                .iter()
                .find(|(_, shape)| top.ptr_eq(shape))
                .map_or("other", |(name, _)| *name)
        };
        assert!(matched, "point ({x}, {y}) expected {expected}, got {actual}");
    }
}

// ---------------------------------------------------------------------------------------------
// 06-06: ElementStub (TMPL-06) is pass-through for hit testing (Pitfall 3).
// ---------------------------------------------------------------------------------------------

fn build_hit_border(_cx: &mut uno_element::TemplateContext) -> Strong<DependencyObject> {
    border_with_background()
}

#[test]
fn element_stub_is_never_a_hit_test_result() {
    use uno_element::element_stub::ElementStub;

    let root = window(100.0, 100.0);
    let grid = Grid::create();
    let stub = ElementStub::create_with_builder(uno_element::TemplateFactory::new(build_hit_border));
    support::set_f64(&stub, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&stub, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    support::append_child(&grid, &stub);
    root.set_content(&grid);
    root.layout().expect("layout");

    let point = Point { x: 50.0, y: 50.0 };
    assert!(!contains(&hits_at(&root, 50.0, 50.0), &stub), "a stub has no content to hit");
    let all = VisualTreeHelper::find_elements_in_host_coordinates_point(point, &grid, true);
    assert!(!contains(&all, &stub), "a stub is skipped even when every element tests its bounds");

    ElementStub::set_load(&stub, true);
    root.layout().expect("layout");
    let content = ElementStub::content(&stub).expect("materialized");
    let hits = hits_at(&root, 50.0, 50.0);
    assert!(contains(&hits, &content), "the real element is hit");
    assert!(!contains(&hits, &stub), "the materialized stub is not");
}

// ---------------------------------------------------------------------------------------------
// 13-06: zoomed content of a ScrollViewer. The scale was only on the picture, so a tap hit what
// would stand there at zoom 1. Uno: `ApplyElementCustomTransform` (UIElement.cs:702).
// ---------------------------------------------------------------------------------------------

mod zoomed {
    use std::cell::RefCell;
    use std::ffi::c_void;

    use uno_element::scrolling::ScrollViewer;
    use uno_element::{
        Button, Control, ControlTemplate, EventIndex, RoutedEventArgs, ScrollContentPresenter, TemplateContext,
        TemplateFactory, window_input,
    };
    use uno_host::input_event::{
        InputKind, PointerDeviceKind, UNO_INPUT_FLAG_IN_CONTACT, UNO_INPUT_FLAG_IN_RANGE, UNO_INPUT_FLAG_LEFT_BUTTON,
        UNO_INPUT_FLAG_PRIMARY,
    };
    use uno_meta::tables::{
        EVENT_BUTTONBASE_CLICK, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY,
        PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, PROP_SCROLLVIEWER_ZOOMMODE, PROP_STACKPANEL_ORIENTATION,
    };

    use super::*;

    thread_local! {
        static CLICKS: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
    }

    extern "C" fn on_click(label: *mut c_void, _sender: &DependencyObject, _args: &mut RoutedEventArgs) {
        CLICKS.with(|clicks| clicks.borrow_mut().push(label as usize));
    }

    fn sized(element: Strong<DependencyObject>, width: f64, height: f64) -> Strong<DependencyObject> {
        support::set_f64(&element, PROP_FRAMEWORKELEMENT_WIDTH, width);
        support::set_f64(&element, PROP_FRAMEWORKELEMENT_HEIGHT, height);
        support::set_enum(&element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
        support::set_enum(&element, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
        element
    }

    fn templated(
        control: Strong<DependencyObject>,
        template: fn(&mut TemplateContext) -> Strong<DependencyObject>,
    ) -> Strong<DependencyObject> {
        let template = ControlTemplate::create_for_target(control.type_index(), TemplateFactory::new(template));
        Control::set_template(&control, Some(&template)).expect("Template");
        control
    }

    /// Five buttons of 40 x 40 px in a row, with the labels 0 to 4.
    fn row() -> Strong<DependencyObject> {
        fn face(_cx: &mut TemplateContext) -> Strong<DependencyObject> {
            border_with_background()
        }
        let row = sized(StackPanel::create(), 200.0, 40.0);
        support::set_enum(&row, PROP_STACKPANEL_ORIENTATION, 1);
        for label in 0..5_usize {
            let button = sized(templated(Button::create(), face), 40.0, 40.0);
            let click = EventIndex(EVENT_BUTTONBASE_CLICK);
            UIElement::add_handler(&button, click, on_click, label as *mut c_void, None, false);
            support::append_child(&row, &button);
        }
        row
    }

    fn viewer(width: f64, height: f64, content: &Strong<DependencyObject>) -> Strong<DependencyObject> {
        fn presenter(cx: &mut TemplateContext) -> Strong<DependencyObject> {
            let presenter = ScrollContentPresenter::create();
            cx.register_name("ScrollContentPresenter", &presenter).expect("ScrollContentPresenter");
            presenter
        }
        let viewer = sized(templated(ScrollViewer::create(), presenter), width, height);
        ContentControl::set_content(&viewer, Value::Object(content.clone())).expect("Content");
        support::set_enum(&viewer, PROP_SCROLLVIEWER_HORIZONTALSCROLLBARVISIBILITY, 1);
        support::set_enum(&viewer, PROP_SCROLLVIEWER_HORIZONTALSCROLLMODE, 1);
        support::set_enum(&viewer, PROP_SCROLLVIEWER_ZOOMMODE, 1);
        viewer
    }

    fn zoom(viewer: &Strong<DependencyObject>, x: f64, y: f64, zoom: f32) {
        ScrollViewer::change_view_with_animation(viewer, Some(x), Some(y), Some(zoom), true).expect("ChangeView");
    }

    fn load(content: &Strong<DependencyObject>) -> support::TestRoot {
        let root = window(400.0, 400.0);
        root.set_content(content);
        root.layout().expect("layout");
        root.pump();
        root
    }

    /// The label of the button that a tap at this place clicks.
    fn tap(root: &support::TestRoot, (x, y): (f64, f64), at_ms: u64) -> Vec<usize> {
        root.pump();
        root.layout().expect("layout");
        let pressed = UNO_INPUT_FLAG_IN_CONTACT | UNO_INPUT_FLAG_LEFT_BUTTON;
        for (kind, flags) in [(InputKind::PointerDown, pressed), (InputKind::PointerUp, 0)] {
            let event = support::pointer_event(kind, 1, PointerDeviceKind::Touch, x, y, at_ms * 1_000_000)
                .with_flags(flags | UNO_INPUT_FLAG_IN_RANGE | UNO_INPUT_FLAG_PRIMARY);
            window_input(&root.content_root(), &event).expect("input");
        }
        CLICKS.with(RefCell::take)
    }

    pub(super) fn check() {
        let mut wrong = Vec::new();
        let mut expect = |what: &str, clicked: Vec<usize>, expected: &[usize]| {
            if clicked != expected {
                wrong.push(format!("{what}: clicked {clicked:?}, expected {expected:?}"));
            }
        };

        // 80 px each: the third one stands from 160 to 240.
        let content = row();
        let area = viewer(300.0, 300.0, &content);
        let root = load(&area);
        expect("zoom 1", tap(&root, (100.0, 20.0), 1000), &[2]);
        zoom(&area, 0.0, 0.0, 2.0);
        // 80 px high, in the middle of 300.
        expect("zoom 2", tap(&root, (170.0, 150.0), 2000), &[2]);
        expect("zoom 2, its last pixel", tap(&root, (239.0, 189.0), 3000), &[2]);
        expect("zoom 2, below the row", tap(&root, (170.0, 195.0), 4000), &[]);
        zoom(&area, 100.0, 0.0, 2.0);
        expect("zoom 2, scrolled by 100", tap(&root, (70.0, 150.0), 5000), &[2]);
        expect("zoom 2, scrolled by 100, the end", tap(&root, (290.0, 150.0), 6000), &[4]);
        // 20 px each, from 100 on.
        zoom(&area, 0.0, 0.0, 0.5);
        expect("zoom 0.5 in the middle", tap(&root, (145.0, 150.0), 7000), &[2]);
        expect("zoom 0.5, beside the row", tap(&root, (95.0, 150.0), 8000), &[]);

        // Moved by 10 px of its own, which are 20 on the screen.
        let translate = TranslateTransform::create();
        TranslateTransform::set_x(&translate, 10.0).expect("X");
        content.set_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM), Value::Object(translate)).expect("RenderTransform");
        zoom(&area, 0.0, 0.0, 2.0);
        expect("with a RenderTransform", tap(&root, (175.0, 150.0), 9000), &[1]);
        expect("with a RenderTransform", tap(&root, (185.0, 150.0), 10_000), &[2]);

        // 40 px at zoom 1.5 in one at zoom 2: 120 px each.
        let inner = viewer(150.0, 60.0, &row());
        let outer = viewer(300.0, 120.0, &inner);
        let root = load(&outer);
        zoom(&inner, 60.0, 0.0, 1.5);
        zoom(&outer, 0.0, 0.0, 2.0);
        // The third one starts at 2 * (120 - 60) = 120.
        expect("nested", tap(&root, (125.0, 60.0), 1000), &[2]);
        expect("nested, one before", tap(&root, (115.0, 60.0), 2000), &[1]);
        expect("nested, one after", tap(&root, (245.0, 60.0), 3000), &[3]);
        assert!(wrong.is_empty(), "{wrong:#?}");
    }
}

#[test]
fn a_tap_in_zoomed_content_hits_what_is_drawn_there() {
    zoomed::check();
}
