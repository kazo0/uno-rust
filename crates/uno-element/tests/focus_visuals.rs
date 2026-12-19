//! System focus-visual tests (TREE-06, D-11): the WinUI fallback focus rectangle drawn as
//! root-owned composition visuals, with no `ControlTemplate`, theme resource or Phase 4 code.
//!
//! Written from WinUI `FocusRectManager.cpp` (`GetDefaultFocusOptions`, `ConfigureFocusElement`,
//! `UpdateFocusRect`) and `focusmgr.cpp` (`GetFocusTarget`) first; the Uno
//! `Given_FrameworkElement_FocusVisuals` and `Given_SystemFocusVisual` cases that need only this
//! behaviour are ported at the end under their mapped names.

mod support;

use uno_base::Strong;
use uno_composition::{CompositionColorBrush, CompositionRectangleGeometry, ShapeVisual};
use uno_element::focus_rect::{default_options, options_for, should_show};
use uno_element::scrolling::ScrollViewer;
use uno_element::{
    Border, Button, ContentControl, Control, ControlTemplate, FocusState, Grid, Panel,
    RotateTransform, ScaleTransform, ScrollContentPresenter, StackPanel, TemplateContext,
    TemplateFactory, TranslateTransform, UIElement, UIElementCollection, Viewbox, prepare_frame,
};
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_FRAMEWORKELEMENT_FOCUSVISUALMARGIN, PROP_FRAMEWORKELEMENT_FOCUSVISUALPRIMARYBRUSH,
    PROP_FRAMEWORKELEMENT_FOCUSVISUALPRIMARYTHICKNESS,
    PROP_FRAMEWORKELEMENT_FOCUSVISUALSECONDARYBRUSH,
    PROP_FRAMEWORKELEMENT_FOCUSVISUALSECONDARYTHICKNESS, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_UIELEMENT_RENDERTRANSFORM, PROP_UIELEMENT_USESYSTEMFOCUSVISUALS,
    TYPE_SCROLLVIEWER,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, Point, SizeF, Thickness};

fn color(argb: u32) -> Color {
    Color {
        a: (argb >> 24) as u8,
        r: (argb >> 16) as u8,
        g: (argb >> 8) as u8,
        b: argb as u8,
    }
}

fn solid(argb: u32) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    brush
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(color(argb))),
        )
        .expect("SolidColorBrush.Color");
    brush
}

fn set_f64(element: &DependencyObject, property: u32, value: f64) {
    element
        .set_value(PropertyIndex(property), Value::F64(value))
        .expect("f64 property");
}

fn set_bool(element: &DependencyObject, property: u32, value: bool) {
    element
        .set_value(PropertyIndex(property), Value::Bool(value))
        .expect("bool property");
}

fn set_enum(element: &DependencyObject, property: u32, value: i64) {
    element
        .set_value(PropertyIndex(property), Value::Enum(value))
        .expect("enum property");
}

fn set_thickness(element: &DependencyObject, property: u32, thickness: Thickness) {
    element
        .set_value(PropertyIndex(property), Value::Struct(StructValue::Thickness(thickness)))
        .expect("Thickness property");
}

fn thickness(left: f64, top: f64, right: f64, bottom: f64) -> Thickness {
    Thickness {
        left,
        top,
        right,
        bottom,
    }
}

fn uniform(value: f64) -> Thickness {
    thickness(value, value, value, value)
}

fn append(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append child");
}

fn new_root() -> support::TestRoot {
    support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 200.0,
        },
        1.0,
    )
}

/// A 50x30 control at the top-left of its slot that shows system focus visuals.
fn focusable_control() -> Strong<DependencyObject> {
    let control = ContentControl::create();
    set_f64(&control, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    set_f64(&control, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    set_enum(&control, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    set_enum(&control, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    set_bool(&control, PROP_UIELEMENT_USESYSTEMFOCUSVISUALS, true);
    control
}

fn frame(root: &support::TestRoot) {
    prepare_frame(&root.content_root(), 0).expect("prepare frame");
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Bar {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    color: u32,
}

/// The overlay's rectangles: one entry per overlay child (outer, then inner), each with its
/// four border bars (top, bottom, left, right).
fn overlay_rectangles(root: &support::TestRoot) -> Vec<Vec<Bar>> {
    let overlay = root.content_root().focus_overlay();
    let children = overlay.children();
    let mut rectangles = Vec::new();
    for index in 0..children.count() {
        let visual = children.at(index).expect("overlay child visual");
        let shape_visual = ShapeVisual::try_from_object(&visual.composition_object())
            .expect("overlay child is a ShapeVisual");
        let shapes = shape_visual.shapes();
        // Bars are stored in the element's local coordinates; the visual's transform places
        // them in root coordinates (axis-aligned bounds of the transformed bar).
        let matrix = visual.total_matrix();
        let mut bars = Vec::new();
        for shape_index in 0..shapes.count() {
            let shape = shapes.at(shape_index).expect("shape");
            let geometry = shape.geometry().expect("shape geometry");
            let rectangle = CompositionRectangleGeometry::try_from_object(&geometry.composition_object())
                .expect("rectangle geometry");
            let brush = shape.fill_brush().expect("shape fill brush");
            let color_brush = CompositionColorBrush::try_from_object(&brush.composition_object())
                .expect("solid colour brush");
            let offset = rectangle.offset();
            let size = rectangle.size();
            let (x, y, w, h) = (offset[0], offset[1], size[0], size[1]);
            let corners = [(x, y), (x + w, y), (x + w, y + h), (x, y + h)];
            let mut min_x = f32::INFINITY;
            let mut min_y = f32::INFINITY;
            let mut max_x = f32::NEG_INFINITY;
            let mut max_y = f32::NEG_INFINITY;
            for (px, py) in corners {
                let tx = px * matrix[0] + py * matrix[4] + matrix[12];
                let ty = px * matrix[1] + py * matrix[5] + matrix[13];
                min_x = min_x.min(tx);
                min_y = min_y.min(ty);
                max_x = max_x.max(tx);
                max_y = max_y.max(ty);
            }
            bars.push(Bar {
                x: min_x,
                y: min_y,
                w: max_x - min_x,
                h: max_y - min_y,
                color: color_brush.color(),
            });
        }
        rectangles.push(bars);
    }
    rectangles
}

fn outer_top(root: &support::TestRoot) -> Bar {
    let rectangles = overlay_rectangles(root);
    assert_eq!(rectangles.len(), 2, "outer and inner focus rectangles expected");
    assert_eq!(rectangles[0].len(), 4, "four bars per rectangle");
    rectangles[0][0]
}

fn overlay_child_count(root: &support::TestRoot) -> usize {
    root.content_root().focus_overlay().children().count()
}

/// An unset `FocusVisualSecondaryBrush` resolves `SystemAltMediumColor` under the Light theme
/// (`GetDefaultFocusVisualBrush`; generic.xaml:4129 `#99FFFFFF`, the built-in system colors).
const LIGHT_SECONDARY: u32 = 0x99FF_FFFF;

fn assert_bar(actual: Bar, x: f32, y: f32, w: f32, h: f32, color: u32, what: &str) {
    let expected = Bar { x, y, w, h, color };
    assert_eq!(actual, expected, "{what}");
}

// ---- Task 3 behaviours ----

#[test]
fn keyboard_focus_shows_outer_and_inner_rectangles() {
    let root = new_root();
    let panel = StackPanel::create();
    let control = focusable_control();
    append(&panel, &control);
    root.set_content(&panel);
    assert!(UIElement::focus(&control, FocusState::Keyboard));
    frame(&root);

    let rectangles = overlay_rectangles(&root);
    assert_eq!(rectangles.len(), 2, "outer and inner rectangles");
    let outer = &rectangles[0];
    let inner = &rectangles[1];
    assert_eq!(outer.len(), 4, "four bars per rectangle");

    // Outer: thickness 2 at the element bounds (0, 0, 50, 30), black.
    assert_bar(outer[0], 0.0, 0.0, 50.0, 2.0, 0xFF00_0000, "outer top");
    assert_bar(outer[1], 0.0, 28.0, 50.0, 2.0, 0xFF00_0000, "outer bottom");
    assert_bar(outer[2], 0.0, 2.0, 2.0, 26.0, 0xFF00_0000, "outer left");
    assert_bar(outer[3], 48.0, 2.0, 2.0, 26.0, 0xFF00_0000, "outer right");

    // Inner: thickness 1 inside the outer rectangle (2, 2, 46, 26), SystemAltMediumColor.
    assert_bar(inner[0], 2.0, 2.0, 46.0, 1.0, LIGHT_SECONDARY, "inner top");
    assert_bar(inner[1], 2.0, 27.0, 46.0, 1.0, LIGHT_SECONDARY, "inner bottom");
    assert_bar(inner[2], 2.0, 3.0, 1.0, 24.0, LIGHT_SECONDARY, "inner left");
    assert_bar(inner[3], 47.0, 3.0, 1.0, 24.0, LIGHT_SECONDARY, "inner right");
}

#[test]
fn unset_brushes_use_winui_default_colors_and_solid_brushes_are_read() {
    let defaults = default_options();
    assert_eq!(defaults.primary_color, 0xFF00_0000, "black outer fallback");
    assert_eq!(defaults.secondary_color, 0xFFFF_FFFF, "white inner fallback");
    assert_eq!(defaults.primary_thickness, uniform(2.0));
    assert_eq!(defaults.secondary_thickness, uniform(1.0));
    assert_eq!(defaults.margin, uniform(0.0));

    let root = new_root();
    let panel = StackPanel::create();
    let control = focusable_control();
    append(&panel, &control);
    root.set_content(&panel);
    assert!(UIElement::focus(&control, FocusState::Keyboard));
    frame(&root);
    let rectangles = overlay_rectangles(&root);
    assert_eq!(rectangles.len(), 2, "outer and inner focus rectangles expected");
    assert_eq!(rectangles[0][0].color, 0xFF00_0000, "unset primary brush -> black");
    assert_eq!(rectangles[1][0].color, LIGHT_SECONDARY, "unset secondary brush -> SystemAltMediumColor");

    control
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_FOCUSVISUALPRIMARYBRUSH),
            Value::Object(solid(0xFF11_2233)),
        )
        .expect("FocusVisualPrimaryBrush");
    control
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_FOCUSVISUALSECONDARYBRUSH),
            Value::Object(solid(0xFF44_5566)),
        )
        .expect("FocusVisualSecondaryBrush");
    frame(&root);
    let rectangles = overlay_rectangles(&root);
    assert_eq!(rectangles.len(), 2, "outer and inner focus rectangles expected");
    assert_eq!(rectangles[0][0].color, 0xFF11_2233, "solid primary brush is read");
    assert_eq!(rectangles[1][0].color, 0xFF44_5566, "solid secondary brush is read");
}

#[test]
fn focus_visual_margin_expands_and_per_side_thicknesses_are_honoured() {
    let root = new_root();
    let panel = StackPanel::create();
    let control = focusable_control();
    set_thickness(&control, PROP_FRAMEWORKELEMENT_FOCUSVISUALMARGIN, uniform(-3.0));
    set_thickness(
        &control,
        PROP_FRAMEWORKELEMENT_FOCUSVISUALPRIMARYTHICKNESS,
        thickness(1.0, 4.0, 2.0, 3.0),
    );
    append(&panel, &control);
    root.set_content(&panel);
    assert!(UIElement::focus(&control, FocusState::Keyboard));
    frame(&root);

    let options = options_for(&control);
    assert_eq!(options.margin, uniform(-3.0));
    assert_eq!(options.primary_thickness, thickness(1.0, 4.0, 2.0, 3.0));

    let rectangles = overlay_rectangles(&root);
    assert_eq!(rectangles.len(), 2, "outer and inner focus rectangles expected");
    let outer = &rectangles[0];
    // Margin -3 on all sides: the rectangle is 3 DIPs outside the element bounds.
    assert_bar(outer[0], -3.0, -3.0, 56.0, 4.0, 0xFF00_0000, "outer top (margin -3, top 4)");
    assert_bar(outer[1], -3.0, 30.0, 56.0, 3.0, 0xFF00_0000, "outer bottom (bottom 3)");
    assert_bar(outer[2], -3.0, 1.0, 1.0, 29.0, 0xFF00_0000, "outer left (left 1)");
    assert_bar(outer[3], 51.0, 1.0, 2.0, 29.0, 0xFF00_0000, "outer right (right 2)");

    let inner = &rectangles[1];
    // Inner bounds: x += left (1), y += top (4), width -= left + right (3), height -= left + right
    // (FocusRectManager.cpp:446-452 uses left + right for both dimensions).
    assert_bar(inner[0], -2.0, 1.0, 53.0, 1.0, LIGHT_SECONDARY, "inner top");
    assert_bar(inner[1], -2.0, 33.0, 53.0, 1.0, LIGHT_SECONDARY, "inner bottom");
    assert_bar(inner[2], -2.0, 2.0, 1.0, 31.0, LIGHT_SECONDARY, "inner left");
    assert_bar(inner[3], 50.0, 2.0, 1.0, 31.0, LIGHT_SECONDARY, "inner right");
}

#[test]
fn pointer_and_programmatic_focus_show_no_overlay() {
    let root = new_root();
    let panel = StackPanel::create();
    let control = focusable_control();
    append(&panel, &control);
    root.set_content(&panel);

    assert!(UIElement::focus(&control, FocusState::Pointer));
    assert!(!should_show(&control, FocusState::Pointer));
    frame(&root);
    assert_eq!(overlay_child_count(&root), 0, "Pointer focus shows no focus rectangle");

    assert!(UIElement::focus(&control, FocusState::Programmatic));
    frame(&root);
    assert_eq!(overlay_child_count(&root), 0, "Programmatic focus shows no focus rectangle");

    assert!(UIElement::focus(&control, FocusState::Keyboard));
    frame(&root);
    assert_eq!(overlay_child_count(&root), 2);
}

#[test]
fn use_system_focus_visuals_false_shows_no_overlay() {
    let root = new_root();
    let panel = StackPanel::create();
    let control = focusable_control();
    set_bool(&control, PROP_UIELEMENT_USESYSTEMFOCUSVISUALS, false);
    append(&panel, &control);
    root.set_content(&panel);

    assert!(UIElement::focus(&control, FocusState::Keyboard));
    assert!(!should_show(&control, FocusState::Keyboard));
    frame(&root);
    assert_eq!(overlay_child_count(&root), 0);
}

#[test]
fn focus_moving_moves_the_rectangle_and_removes_the_old_one() {
    let root = new_root();
    let panel = StackPanel::create();
    let a = focusable_control();
    let b = focusable_control();
    append(&panel, &a);
    append(&panel, &b);
    root.set_content(&panel);

    assert!(UIElement::focus(&a, FocusState::Keyboard));
    frame(&root);
    assert_eq!(outer_top(&root).y, 0.0, "rectangle at A");

    assert!(UIElement::focus(&b, FocusState::Keyboard));
    frame(&root);
    let rectangles = overlay_rectangles(&root);
    assert_eq!(rectangles.len(), 2, "one rectangle pair");
    assert_eq!(rectangles[0][0].y, 30.0, "rectangle moved to B");
    assert!(
        rectangles[0].iter().all(|bar| bar.y >= 30.0),
        "the old rectangle at A is gone"
    );
}

#[test]
fn layout_move_and_resize_follow_on_the_next_frame() {
    let root = new_root();
    let panel = StackPanel::create();
    let spacer = Border::create();
    set_f64(&spacer, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    set_f64(&spacer, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    set_enum(&spacer, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    set_enum(&spacer, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    let control = focusable_control();
    append(&panel, &spacer);
    append(&panel, &control);
    root.set_content(&panel);

    assert!(UIElement::focus(&control, FocusState::Keyboard));
    frame(&root);
    assert_eq!(outer_top(&root).y, 20.0, "rectangle below the 20px spacer");

    set_f64(&spacer, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    set_f64(&control, PROP_FRAMEWORKELEMENT_WIDTH, 80.0);
    frame(&root);
    let top = outer_top(&root);
    assert_eq!(top.y, 40.0, "rectangle followed the layout move");
    assert_eq!(top.w, 80.0, "rectangle followed the resize");
}

#[test]
fn render_transform_is_applied_to_the_rectangle() {
    let root = new_root();
    let panel = StackPanel::create();
    let control = focusable_control();
    let translate = TranslateTransform::create();
    TranslateTransform::set_x(&translate, 10.0).expect("X");
    TranslateTransform::set_y(&translate, 5.0).expect("Y");
    control
        .set_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM), Value::Object(translate))
        .expect("RenderTransform");
    append(&panel, &control);
    root.set_content(&panel);

    assert!(UIElement::focus(&control, FocusState::Keyboard));
    frame(&root);
    let top = outer_top(&root);
    assert_eq!((top.x, top.y), (10.0, 5.0), "rectangle follows the RenderTransform");
}

#[test]
fn removed_or_collapsed_focused_element_clears_the_overlay() {
    // Collapsed.
    let root = new_root();
    let panel = StackPanel::create();
    let a = focusable_control();
    let b = ContentControl::create();
    append(&panel, &a);
    append(&panel, &b);
    root.set_content(&panel);
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    frame(&root);
    assert_eq!(overlay_child_count(&root), 2);

    support::set_visibility(&a, false);
    frame(&root);
    assert_eq!(overlay_child_count(&root), 0, "collapsed element shows no rectangle");

    // Removed from the tree.
    let root = new_root();
    let panel = StackPanel::create();
    let a = focusable_control();
    let b = ContentControl::create();
    append(&panel, &a);
    append(&panel, &b);
    root.set_content(&panel);
    assert!(UIElement::focus(&a, FocusState::Keyboard));
    frame(&root);
    assert_eq!(overlay_child_count(&root), 2);

    let children = Panel::children(&panel).expect("panel children");
    assert!(UIElementCollection::remove(&children, &Value::Object(a.clone())));
    frame(&root);
    assert_eq!(overlay_child_count(&root), 0, "removed element shows no rectangle");
}

#[test]
fn overlay_is_not_hit_testable_and_does_not_change_layout() {
    let root = new_root();
    let panel = StackPanel::create();
    let control = focusable_control();
    append(&panel, &control);
    root.set_content(&panel);
    assert!(UIElement::focus(&control, FocusState::Keyboard));

    frame(&root);
    let slot_before = UIElement::layout_slot(&control);
    let size_before = UIElement::render_size(&control);
    let desired_before = UIElement::desired_size(&control);
    assert_eq!(overlay_child_count(&root), 2);

    frame(&root);
    assert_eq!(UIElement::layout_slot(&control), slot_before, "layout slot unchanged");
    assert_eq!(UIElement::render_size(&control), size_before, "render size unchanged");
    assert_eq!(UIElement::desired_size(&control), desired_before, "desired size unchanged");

    let hits = uno_element::hit_test_point(
        &root.content_root(),
        Point { x: 10.0, y: 10.0 },
        true,
    );
    assert!(
        hits.iter().any(|element| element.ptr_eq(&control)),
        "hit testing reaches the control, not the overlay"
    );
}

// ---- Ported Uno Given_FrameworkElement_FocusVisuals rows ----

/// Uno `Given_FrameworkElement_FocusVisuals.When_PrimaryThickness_Default`.
#[test]
fn when_primary_thickness_default() {
    let element = Border::create();
    let actual = match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FOCUSVISUALPRIMARYTHICKNESS)) {
        Value::Struct(StructValue::Thickness(thickness)) => thickness,
        other => panic!("unexpected value {other:?}"),
    };
    assert_eq!(actual, uniform(2.0));
}

/// Uno `Given_FrameworkElement_FocusVisuals.When_SecondaryThickness_Default`.
#[test]
fn when_secondary_thickness_default() {
    let element = Border::create();
    let actual = match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FOCUSVISUALSECONDARYTHICKNESS)) {
        Value::Struct(StructValue::Thickness(thickness)) => thickness,
        other => panic!("unexpected value {other:?}"),
    };
    assert_eq!(actual, uniform(1.0));
}

/// Uno `Given_FrameworkElement_FocusVisuals.When_Margin_Default`.
#[test]
fn when_margin_default() {
    let element = Border::create();
    let actual = match element.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_FOCUSVISUALMARGIN)) {
        Value::Struct(StructValue::Thickness(thickness)) => thickness,
        other => panic!("unexpected value {other:?}"),
    };
    assert_eq!(actual, uniform(0.0));
}

// ---- Ported Uno Given_SystemFocusVisual rows ----

/// Uno `Given_SystemFocusVisual.When_Focused_Element_Transformed`: the focus visual sits at
/// the transformed element's position. The Uno test uses a RotateTransform; this port places
/// the axis-aligned rectangle at the transformed bounds, so the port uses a TranslateTransform.
#[test]
fn when_focused_element_transformed() {
    let root = new_root();
    let panel = StackPanel::create();
    let control = focusable_control();
    let translate = TranslateTransform::create();
    TranslateTransform::set_x(&translate, 25.0).expect("X");
    TranslateTransform::set_y(&translate, 15.0).expect("Y");
    control
        .set_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM), Value::Object(translate))
        .expect("RenderTransform");
    append(&panel, &control);
    root.set_content(&panel);

    assert!(UIElement::focus(&control, FocusState::Keyboard));
    frame(&root);

    let rectangles = overlay_rectangles(&root);
    assert_eq!(rectangles.len(), 2);
    let focus_point = (rectangles[0][0].x, rectangles[0][0].y);
    assert_eq!(focus_point, (25.0, 15.0));
}

/// Uno `Given_SystemFocusVisual.When_Keyboard_Focus`.
#[test]
fn when_keyboard_focus() {
    let root = new_root();
    let control = focusable_control();
    root.set_content(&control);

    assert!(UIElement::focus(&control, FocusState::Keyboard));
    frame(&root);
    frame(&root);
    assert_eq!(overlay_child_count(&root), 2, "keyboard focus shows the focus visual");
}

/// Uno `Given_SystemFocusVisual.When_Focused_Element_In_Scaled_Viewbox`.
#[test]
fn when_focused_element_in_scaled_viewbox() {
    let root = new_root();
    let inner_viewbox = Viewbox::create();
    set_f64(&inner_viewbox, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    set_f64(&inner_viewbox, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
    let control = focusable_control();
    set_f64(&control, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    set_f64(&control, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    set_bool(&control, PROP_UIELEMENT_USESYSTEMFOCUSVISUALS, true);
    inner_viewbox
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_VIEWBOX_CHILD),
            Value::Object(control.clone()),
        )
        .expect("Viewbox.Child");
    let outer_viewbox = Viewbox::create();
    set_f64(&outer_viewbox, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    set_f64(&outer_viewbox, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    outer_viewbox
        .set_value(
            PropertyIndex(uno_meta::tables::PROP_VIEWBOX_CHILD),
            Value::Object(inner_viewbox.clone()),
        )
        .expect("Viewbox.Child");
    root.set_content(&outer_viewbox);

    assert!(UIElement::focus(&control, FocusState::Keyboard));
    frame(&root);

    let rectangles = overlay_rectangles(&root);
    assert_eq!(rectangles.len(), 2);
    let focus_point = (rectangles[0][0].x, rectangles[0][0].y);
    let button_point = {
        let matrix = UIElement::transform_to_visual(&control, None);
        (matrix.offset_x as f32, matrix.offset_y as f32)
    };
    assert!(
        (focus_point.0 - button_point.0).abs() <= 1.0
            && (focus_point.1 - button_point.1).abs() <= 1.0,
        "focus visual {focus_point:?} should match button position {button_point:?}"
    );
}


/// Uno `Given_SystemFocusVisual.When_Focused_Element_With_Multiple_Parent_Transforms`: the focus
/// visual sits at the same transformed position as the focused element under nested
/// Scale/Rotate/Translate parent transforms (it follows the element's transform, not its
/// axis-aligned bounds).
#[test]
fn when_focused_element_with_multiple_parent_transforms() {
    let root = support::TestRoot::new(
        SizeF {
            width: 500.0,
            height: 500.0,
        },
        1.0,
    );
    let button = Button::create();
    set_f64(&button, PROP_FRAMEWORKELEMENT_WIDTH, 80.0);
    set_f64(&button, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
    set_thickness(
        &button,
        PROP_FRAMEWORKELEMENT_FOCUSVISUALPRIMARYTHICKNESS,
        uniform(2.0),
    );
    set_thickness(
        &button,
        PROP_FRAMEWORKELEMENT_FOCUSVISUALSECONDARYTHICKNESS,
        uniform(2.0),
    );
    set_bool(&button, PROP_UIELEMENT_USESYSTEMFOCUSVISUALS, true);

    let scale = ScaleTransform::create();
    ScaleTransform::set_scale_x(&scale, 1.5).expect("ScaleX");
    ScaleTransform::set_scale_y(&scale, 1.5).expect("ScaleY");
    let scale_container = Border::create();
    set_f64(&scale_container, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    set_f64(&scale_container, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    scale_container
        .set_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM), Value::Object(scale))
        .expect("RenderTransform");
    Border::set_child(&scale_container, Some(&button)).expect("Child");

    let rotate = RotateTransform::create();
    RotateTransform::set_angle(&rotate, 15.0).expect("Angle");
    let rotate_container = Border::create();
    set_f64(&rotate_container, PROP_FRAMEWORKELEMENT_WIDTH, 400.0);
    set_f64(&rotate_container, PROP_FRAMEWORKELEMENT_HEIGHT, 400.0);
    rotate_container
        .set_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM), Value::Object(rotate))
        .expect("RenderTransform");
    Border::set_child(&rotate_container, Some(&scale_container)).expect("Child");

    let translate = TranslateTransform::create();
    TranslateTransform::set_x(&translate, 50.0).expect("X");
    TranslateTransform::set_y(&translate, 30.0).expect("Y");
    let translate_container = Border::create();
    translate_container
        .set_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM), Value::Object(translate))
        .expect("RenderTransform");
    Border::set_child(&translate_container, Some(&rotate_container)).expect("Child");
    root.set_content(&translate_container);

    root.pump();
    assert!(UIElement::focus(&button, FocusState::Keyboard));
    frame(&root);
    frame(&root);

    let overlay = root.content_root().focus_overlay();
    assert_eq!(overlay.children().count(), 2, "outer and inner focus rectangles");
    let focus_visual = overlay.children().at(0).expect("focus visual");
    let focus_matrix = focus_visual.total_matrix();
    let focus_point = (focus_matrix[12], focus_matrix[13]);

    let button_matrix = UIElement::transform_to_visual(&button, None);
    let button_point = (button_matrix.offset_x as f32, button_matrix.offset_y as f32);
    assert!(
        (focus_point.0 - button_point.0).abs() <= 2.0
            && (focus_point.1 - button_point.1).abs() <= 2.0,
        "focus visual origin {focus_point:?} should match button origin {button_point:?}"
    );
}

/// A11Y-02: under high contrast the unset focus brushes resolve the HighContrast column of the
/// built-in system colors (`SystemBaseHighColor` white outer, `SystemAltMediumColor` `#99000000`
/// inner), so the rectangle stays visible on the HighContrast background; turning high contrast
/// off brings the Light colors back on the next frame.
#[test]
fn focus_visual_brushes_follow_high_contrast() {
    use std::sync::Arc;
    use uno_styling::{FixedSystemSettings, clear_system_settings, install_system_settings};

    let root = new_root();
    let panel = StackPanel::create();
    let control = focusable_control();
    append(&panel, &control);
    root.set_content(&panel);
    assert!(UIElement::focus(&control, FocusState::Keyboard));

    let mut settings = FixedSystemSettings::light();
    settings.high_contrast = true;
    install_system_settings(Arc::new(settings));
    frame(&root);
    let rectangles = overlay_rectangles(&root);
    assert_eq!(rectangles.len(), 2, "outer and inner focus rectangles expected");
    assert_eq!(rectangles[0][0].color, 0xFFFF_FFFF, "HighContrast SystemBaseHighColor");
    assert_eq!(rectangles[1][0].color, 0x9900_0000, "HighContrast SystemAltMediumColor");

    install_system_settings(Arc::new(FixedSystemSettings::light()));
    frame(&root);
    let rectangles = overlay_rectangles(&root);
    assert_eq!(rectangles[0][0].color, 0xFF00_0000, "Light SystemBaseHighColor");
    assert_eq!(rectangles[1][0].color, LIGHT_SECONDARY, "Light SystemAltMediumColor");
    clear_system_settings();
}

fn scroll_viewer_template(cx: &mut TemplateContext) -> Strong<DependencyObject> {
    let root = Border::create();
    cx.register_name("Root", &root).expect("Root");
    let grid = Grid::create();
    let presenter = ScrollContentPresenter::create();
    cx.register_name("ScrollContentPresenter", &presenter)
        .expect("ScrollContentPresenter");
    append(&grid, &presenter);
    Border::set_child(&root, Some(&grid)).expect("child");
    root
}

/// Uno `Given_SystemFocusVisual.When_Focused_Element_Scrolled`: scrolling the ScrollViewer that
/// hosts the focused Button moves the focus visual up with it.
#[test]
fn when_focused_element_scrolled() {
    let root = new_root();
    let scroll_viewer = ScrollViewer::create();
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_SCROLLVIEWER),
        TemplateFactory::new(scroll_viewer_template),
    );
    Control::set_template(&scroll_viewer, Some(&template)).expect("template");
    set_f64(&scroll_viewer, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    set_thickness(&scroll_viewer, PROP_FRAMEWORKELEMENT_MARGIN, uniform(30.0));

    let button = Button::create();
    ContentControl::set_content(&button, Value::Str("Test".into())).expect("content");
    set_thickness(&button, PROP_FRAMEWORKELEMENT_FOCUSVISUALPRIMARYTHICKNESS, uniform(10.0));
    set_thickness(&button, PROP_FRAMEWORKELEMENT_FOCUSVISUALSECONDARYTHICKNESS, uniform(10.0));
    set_bool(&button, PROP_UIELEMENT_USESYSTEMFOCUSVISUALS, true);
    let top_border = Border::create();
    set_f64(&top_border, PROP_FRAMEWORKELEMENT_HEIGHT, 150.0);
    set_f64(&top_border, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    let bottom_border = Border::create();
    set_f64(&bottom_border, PROP_FRAMEWORKELEMENT_HEIGHT, 300.0);
    set_f64(&bottom_border, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    let stack_panel = StackPanel::create();
    for child in [&top_border, &button, &bottom_border] {
        append(&stack_panel, child);
    }
    ContentControl::set_content(&scroll_viewer, Value::Object(stack_panel)).expect("content");
    root.set_content(&scroll_viewer);
    root.layout().expect("layout");
    root.pump();

    assert!(UIElement::focus(&button, FocusState::Keyboard));
    frame(&root);
    frame(&root);
    let overlay = root.content_root().focus_overlay();
    assert_eq!(overlay.children().count(), 2, "outer and inner focus rectangles");
    let initial_y = overlay_rectangles(&root)[0][0].y;

    ScrollViewer::change_view_with_animation(&scroll_viewer, None, Some(100.0), None, true)
        .expect("ChangeView");
    root.layout().expect("layout");
    root.pump();
    frame(&root);

    let current_y = overlay_rectangles(&root)[0][0].y;
    assert!(
        current_y < initial_y,
        "focus visual should move up with the scrolled button: {initial_y} -> {current_y}"
    );
}
