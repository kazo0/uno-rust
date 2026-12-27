//! The frame pipeline ticks the animation time manager before layout (ANIM-01, plan 04-03):
//! `composition_target::frame(now_ns)` is the only source of storyboard time, and a value an
//! animation writes this frame is laid out in the same frame (winui@14364e6c
//! `xcpcore.cpp` `CCoreServices::Tick`: time manager before layout and drawing).
//!
//! A storyboard that begins later in the frame gets its first tick after the last layout pass,
//! "necessary for animated values to get set in this frame" (xcpcore.cpp:6247-6270).

mod support;

use std::cell::RefCell;
use std::ffi::c_void;

use uno_anim::{DoubleAnimation, Storyboard, time_manager};
use uno_base::Strong;
use uno_element::simple_transitions::{BrushTransition, effective_background_color};
use uno_element::{
    Border, Canvas, FrameworkElement, Panel, RectangleGeometry, RoutedEventArgs, TransformCollection,
    TransformGroup, TranslateTransform, UIElement, UIElementCollection, composition_target, prepare_frame,
};
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_BACKGROUNDTRANSITION,
    PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION, PROP_DOUBLEANIMATION_FROM,
    PROP_DOUBLEANIMATION_TO, PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_GEOMETRY_TRANSFORM, PROP_SOLIDCOLORBRUSH_COLOR, PROP_TIMELINE_DURATION,
    PROP_TRANSLATETRANSFORM_Y, PROP_UIELEMENT_CLIP, PROP_UIELEMENT_OPACITY,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, Duration, SizeF};

#[test]
fn frame_ticks_storyboard_before_layout() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 100.0,
        },
        1.0,
    );
    let canvas = Canvas::create();
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    let children = Panel::children(&canvas).expect("canvas children");
    UIElementCollection::append(&children, Value::Object(border.clone())).expect("append");
    root.set_content(&canvas);

    let animation = DoubleAnimation::create();
    let set = |property: u32, value: Value| {
        animation
            .set_value(PropertyIndex(property), value)
            .expect("set");
    };
    set(PROP_DOUBLEANIMATION_FROM, Value::F64(50.0));
    set(PROP_DOUBLEANIMATION_TO, Value::F64(150.0));
    set(
        PROP_TIMELINE_DURATION,
        Value::Struct(StructValue::Duration(Duration::TimeSpan(10_000_000))),
    );
    // Width is a layout (dependent) property: it animates only when opted in.
    set(
        PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION,
        Value::Bool(true),
    );
    Storyboard::set_target(&animation, &border).expect("target");
    Storyboard::set_target_property(&animation, "Width").expect("target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("child");

    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    Storyboard::begin(&storyboard).expect("begin");
    composition_target::frame(&root.content_root(), &factory, 1_000_000_000).expect("frame");
    assert_eq!(UIElement::render_size(&border).width, 50.0);
    composition_target::frame(&root.content_root(), &factory, 1_500_000_000).expect("frame");
    assert_eq!(UIElement::render_size(&border).width, 100.0);

    Storyboard::stop(&storyboard).expect("stop");
    composition_target::frame(&root.content_root(), &factory, 1_600_000_000).expect("frame");
    assert_eq!(UIElement::render_size(&border).width, 50.0);
}

const MS: u64 = 1_000_000;

thread_local! {
    /// The storyboard that the test's handler begins, once.
    static TO_BEGIN: RefCell<Option<Strong<DependencyObject>>> = const { RefCell::new(None) };
}

fn begin_pending() {
    if let Some(storyboard) = TO_BEGIN.take() {
        Storyboard::begin(&storyboard).expect("begin");
    }
}

extern "C" fn begin_from_event(_: *mut c_void, _: &DependencyObject, _: &mut RoutedEventArgs) {
    begin_pending();
}

fn begin_from_rendering(_ctx: usize, _now_ns: u64) {
    begin_pending();
}

fn begin_from_phased_work(_ctx: usize, _now_ns: u64, _budget_ns: u64) -> bool {
    begin_pending();
    false
}

/// A root with one 50 x 20 Border in a Canvas; no frame has run yet.
fn root_with_border() -> (support::TestRoot, Strong<DependencyObject>) {
    let root = support::TestRoot::new(SizeF { width: 200.0, height: 100.0 }, 1.0);
    let canvas = Canvas::create();
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    support::append_child(&canvas, &border);
    root.set_content(&canvas);
    (root, border)
}

/// Makes the next handler begin a one-second animation of `property` on `target`.
fn begin_later(target: &Strong<DependencyObject>, property: &str, from: f64, to: f64) {
    let animation = DoubleAnimation::create();
    let set = |property: u32, value: Value| {
        animation.set_value(PropertyIndex(property), value).expect("set");
    };
    set(PROP_DOUBLEANIMATION_FROM, Value::F64(from));
    set(PROP_DOUBLEANIMATION_TO, Value::F64(to));
    set(PROP_TIMELINE_DURATION, Value::Struct(StructValue::Duration(Duration::TimeSpan(10_000_000))));
    set(PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION, Value::Bool(true));
    Storyboard::set_target(&animation, target).expect("target");
    Storyboard::set_target_property(&animation, property).expect("target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("child");
    TO_BEGIN.set(Some(storyboard));
}

fn on_event(element: &Strong<DependencyObject>, event: uno_element::EventIndex) {
    UIElement::add_handler(element, event, begin_from_event, std::ptr::null_mut(), None, false);
}

/// The frame at 16 ms begins the fade and shows 0.25; the frame at 32 ms shows 16 ms of progress.
/// Both are read from the visual, which is what the frame draws, and from the property.
fn assert_fade_starts_in_this_frame(root: &support::TestRoot, border: &Strong<DependencyObject>) {
    for (now_ms, expected) in [(16, 0.25), (32, 0.262)] {
        assert!(prepare_frame(&root.content_root(), now_ms * MS).expect("frame"), "the fade runs");
        assert!(TO_BEGIN.with_borrow(Option::is_none), "the handler ran");
        let visual = f64::from(UIElement::visual(border).opacity());
        assert!((visual - expected).abs() < 1e-6, "visual at {now_ms} ms: {visual}, not {expected}");
        let Value::F64(property) = border.get_value(PropertyIndex(PROP_UIELEMENT_OPACITY)) else {
            panic!("Opacity is a double");
        };
        assert!((property - expected).abs() < 1e-6, "property at {now_ms} ms: {property}, not {expected}");
    }
}

#[test]
fn a_fade_begun_by_a_loaded_handler_starts_in_that_frame() {
    let (root, border) = root_with_border();
    begin_later(&border, "Opacity", 0.25, 1.0);
    on_event(&border, FrameworkElement::LOADED);
    assert_fade_starts_in_this_frame(&root, &border);
}

#[test]
fn a_fade_begun_during_layout_starts_in_that_frame() {
    let (root, border) = root_with_border();
    begin_later(&border, "Opacity", 0.25, 1.0);
    on_event(&border, FrameworkElement::SIZE_CHANGED);
    assert_fade_starts_in_this_frame(&root, &border);
}

#[test]
fn a_fade_begun_by_a_rendering_handler_starts_in_that_frame() {
    let (root, border) = root_with_border();
    begin_later(&border, "Opacity", 0.25, 1.0);
    let token = composition_target::add_rendering_handler(begin_from_rendering, 0);
    assert_fade_starts_in_this_frame(&root, &border);
    composition_target::remove_rendering_handler(token);
}

#[test]
fn a_fade_begun_by_phased_work_starts_in_that_frame() {
    let (root, border) = root_with_border();
    begin_later(&border, "Opacity", 0.25, 1.0);
    let token = composition_target::register_phased_work(begin_from_phased_work, 0);
    assert_fade_starts_in_this_frame(&root, &border);
    composition_target::unregister_phased_work(token);
}

/// No layout pass follows the second tick in WinUI, so the new Width is laid out one frame later.
#[test]
fn a_width_animation_begun_by_a_loaded_handler_is_laid_out_in_the_next_frame() {
    let (root, border) = root_with_border();
    begin_later(&border, "Width", 120.0, 180.0);
    on_event(&border, FrameworkElement::LOADED);

    assert!(prepare_frame(&root.content_root(), 0).expect("frame"));
    assert_eq!(border.get_value(PropertyIndex(PROP_FRAMEWORKELEMENT_WIDTH)), Value::F64(120.0));
    assert_eq!(UIElement::render_size(&border).width, 50.0);

    assert!(prepare_frame(&root.content_root(), 500 * MS).expect("frame"));
    assert_eq!(UIElement::render_size(&border).width, 150.0);
}

#[test]
fn a_fade_begun_by_a_loaded_handler_asks_for_frames_until_it_ends() {
    let (root, border) = root_with_border();
    begin_later(&border, "Opacity", 0.25, 1.0);
    on_event(&border, FrameworkElement::LOADED);
    let frame = |now_ms: u64| prepare_frame(&root.content_root(), now_ms * MS).expect("frame");
    for now_ms in (0..1000).step_by(100) {
        assert!(frame(now_ms), "at {now_ms} ms");
    }
    frame(1000);
    assert_eq!(UIElement::visual(&border).opacity(), 1.0);
    assert!(!frame(1100), "it has ended");
    assert_eq!(time_manager::next_tick_ns(), None);
}

fn solid(color: Color) -> Value {
    let brush = SolidColorBrush::create();
    brush
        .set_value(PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR), Value::Struct(StructValue::Color(color)))
        .expect("color");
    Value::Object(brush)
}

const RED: Color = Color { a: 255, r: 255, g: 0, b: 0 };
const BLUE: Color = Color { a: 255, r: 0, g: 0, b: 255 };

extern "C" fn turn_blue(_: *mut c_void, sender: &DependencyObject, _: &mut RoutedEventArgs) {
    sender.set_value(PropertyIndex(PROP_BORDER_BACKGROUND), solid(BLUE)).expect("background");
}

/// A host that draws only when `prepare_frame` says so must not stop on the first colour.
#[test]
fn a_brush_transition_started_by_a_loaded_handler_asks_for_frames_until_it_ends() {
    let (root, border) = root_with_border();
    border.set_value(PropertyIndex(PROP_BORDER_BACKGROUND), solid(RED)).expect("background");
    let transition = BrushTransition::create();
    BrushTransition::set_duration_ticks(&transition, 100 * 10_000).expect("duration");
    border
        .set_value(PropertyIndex(PROP_BORDER_BACKGROUNDTRANSITION), Value::Object(transition))
        .expect("transition");
    UIElement::add_handler(&border, FrameworkElement::LOADED, turn_blue, std::ptr::null_mut(), None, false);

    let frame = |now_ms: u64| prepare_frame(&root.content_root(), now_ms * MS).expect("frame");
    // The frame that starts it shows the old colour, and so does the next one: the transition's
    // clock starts there.
    for now_ms in [0, 16] {
        assert!(frame(now_ms), "at {now_ms} ms");
        assert_eq!(effective_background_color(&border), Some(RED), "at {now_ms} ms");
    }
    assert!(frame(66));
    assert_eq!(effective_background_color(&border), Some(Color { a: 255, r: 127, g: 0, b: 127 }));
    frame(116);
    assert_eq!(effective_background_color(&border), None);
    assert!(!frame(132), "it has ended");
}

#[test]
fn an_idle_tree_asks_for_no_frame() {
    let (root, _border) = root_with_border();
    prepare_frame(&root.content_root(), 0).expect("frame");
    assert!(!prepare_frame(&root.content_root(), 16 * MS).expect("frame"));
    assert_eq!(time_manager::next_tick_ns(), None);
}

/// The transform of a `Clip` is independent (`CDoubleAnimation::
/// FindIndependentAnimationTargetsRecursive`), also inside a group: the walk from the transform
/// reaches the element over the group and the geometry. The Fluent CommandBar moves the clips of
/// its bar and of its menu so.
#[test]
fn an_animation_of_a_clip_transform_inside_a_group_runs() {
    let (root, border) = root_with_border();
    let geometry = RectangleGeometry::create();
    let transform = TranslateTransform::create();
    let group = TransformGroup::create();
    let children = TransformGroup::children(&group).expect("Children");
    TransformCollection::append(&children, Value::Object(transform.clone())).expect("append");
    geometry
        .set_value(PropertyIndex(PROP_GEOMETRY_TRANSFORM), Value::Object(group))
        .expect("Transform");
    border.set_value(PropertyIndex(PROP_UIELEMENT_CLIP), Value::Object(geometry)).expect("Clip");
    let frame = |ms: u64| prepare_frame(&root.content_root(), ms * 1_000_000).expect("frame");
    frame(1);

    let animation = DoubleAnimation::create();
    for (property, value) in [
        (PROP_DOUBLEANIMATION_TO, Value::F64(10.0)),
        (PROP_TIMELINE_DURATION, Value::Struct(StructValue::Duration(Duration::TimeSpan(1_000_000)))),
    ] {
        animation.set_value(PropertyIndex(property), value).expect("set");
    }
    Storyboard::set_target(&animation, &transform).expect("target");
    Storyboard::set_target_property(&animation, "Y").expect("target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("child");
    Storyboard::begin(&storyboard).expect("begin");
    frame(10);
    frame(60);
    let y = || transform.get_value(PropertyIndex(PROP_TRANSLATETRANSFORM_Y));
    assert!(matches!(y(), Value::F64(y) if y > 0.0 && y < 10.0), "{:?}", y());
    frame(200);
    assert_eq!(y(), Value::F64(10.0));
}
