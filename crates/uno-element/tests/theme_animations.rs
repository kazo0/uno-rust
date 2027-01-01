//! Theme animations and theme transitions (ANIM-03, D-07).
//!
//! Ported from Uno's runtime tests:
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ThemeAnimation.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ThemeGeneratorHelper.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ThemeGeneratedTimeline.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_TransitionTarget.cs
//!
//! XAML-built trees are translated to code-built trees with citations (D-12). Time comes from
//! `composition_target::frame(now_ns)` on the test root (the fake clock), never a wall clock.
//! Where WinUI animates the internal `TransitionTarget`, this port animates the theme layer: two
//! hidden properties of the element (opacity and origin) and a hidden `CompositeTransform`.

mod support;

use uno_anim::{
    DoubleAnimation, DoubleAnimationUsingKeyFrames, DynamicTimeline, KeySpline, LinearDoubleKeyFrame,
    ObjectAnimationUsingKeyFrames, SplineDoubleKeyFrame, Storyboard, StoryboardError,
};
use uno_base::Strong;
use uno_element::theme_generator::{
    TA_DRAGBETWEENENTER_AFFECTED, TA_DRAGSOURCESTART_AFFECTED, TA_DRAGSOURCESTART_DRAGSOURCE,
    TA_FADEIN_SHOWN, TA_FADEOUT_HIDDEN, TAS_DRAGBETWEENENTER, TAS_DRAGSOURCESTART, TAS_FADEIN,
    TAS_FADEOUT, ThemeGenerator, ThemeGeneratorHelper, TimingFunction,
};
use uno_element::simple_transitions::{
    self,
    TRIGGER_LAYOUT, TRIGGER_LOAD, TRIGGER_UNLOAD, VECTOR3_COMPONENT_X, VECTOR3_COMPONENT_Y,
};
use uno_element::{
    Border, BrushTransition, Canvas, CompositeTransform, ContentPresenter, ContentThemeTransition,
    DragItemThemeAnimation, DragOverThemeAnimation, DrillInThemeAnimation,
    DrillOutThemeAnimation, DropTargetItemThemeAnimation, EdgeUIThemeTransition,
    FadeInThemeAnimation, FadeOutThemeAnimation, Grid, NavigationTransitionInfo,
    PaneThemeTransition, PointerDownThemeAnimation, PointerUpThemeAnimation,
    PopInThemeAnimation, PopOutThemeAnimation, PopupThemeTransition, RectangleGeometry,
    RepositionThemeAnimation, ScalarTransition, SplitCloseThemeAnimation,
    SplitOpenThemeAnimation, StackPanel, SwipeBackThemeAnimation, SwipeHintThemeAnimation,
    Transition, TransitionCollection, TranslateTransform, UIElement, Vector3Transition, activate,
    composition_target, theme_layer,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::{self, PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, Duration, Point, SizeF};

/// A headless test root on the fake clock plus the Skia factory the frame pipeline needs.
struct Scene {
    root: support::TestRoot,
    factory: SkiaDrawingFactory,
}

impl Scene {
    fn new() -> Scene {
        Scene {
            root: support::TestRoot::new(
                SizeF {
                    width: 200.0,
                    height: 200.0,
                },
                1.0,
            ),
            factory: SkiaDrawingFactory::load_default().expect("load skia"),
        }
    }

    fn host(&self, border: &Strong<DependencyObject>) {
        self.root.set_content(border);
    }

    /// Runs one frame at `now_ms` on the fake clock.
    fn frame(&self, now_ms: u64) {
        composition_target::frame(
            &self.root.content_root(),
            &self.factory,
            now_ms * 1_000_000,
        )
        .expect("frame");
    }
}

/// Begins `animation` on `target` as the child of a new Storyboard, which it returns.
fn begin(
    animation: &Strong<DependencyObject>,
    target: &Strong<DependencyObject>,
) -> Strong<DependencyObject> {
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, animation).expect("a Storyboard takes a theme animation");
    Storyboard::set_target(animation, target).expect("target");
    Storyboard::begin(&storyboard).expect("begin");
    storyboard
}

/// The storyboard that a theme animation made when it began.
fn generated(animation: &DependencyObject) -> Strong<DependencyObject> {
    Storyboard::children(animation).into_iter().next().expect("the generated storyboard")
}

fn opacity(element: &DependencyObject) -> f64 {
    match element.get_value(PropertyIndex(PROP_UIELEMENT_OPACITY)) {
        Value::F64(value) => value,
        _ => 1.0,
    }
}

fn f64_property(element: &DependencyObject, property: u32) -> f64 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

fn point_property(element: &DependencyObject, property: u32) -> (f64, f64) {
    match element.get_value(PropertyIndex(property)) {
        Value::Struct(StructValue::Point(point)) => (point.x, point.y),
        _ => (0.0, 0.0),
    }
}

fn set_object(element: &DependencyObject, property: u32, object: &Strong<DependencyObject>) {
    element
        .set_value(PropertyIndex(property), Value::Object(object.clone()))
        .expect("object property");
}

fn border_with_opacity(scene: &Scene, value: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    support::set_f64(&border, PROP_UIELEMENT_OPACITY, value);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    scene.host(&border);
    border
}

/// The same with the hidden opacity of the theme layer, which the generators animate.
fn border_with_layer_opacity(scene: &Scene, value: f64) -> Strong<DependencyObject> {
    let border = border_with_opacity(scene, 1.0);
    set_layer_opacity(&border, value);
    border
}

fn border() -> Strong<DependencyObject> {
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    border
}

fn render_transform(element: &DependencyObject) -> Strong<DependencyObject> {
    match element.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM)) {
        Value::Object(transform) => transform,
        _ => panic!("element has no RenderTransform object"),
    }
}

/// The hidden transform that the generators animate.
fn layer_transform(element: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    theme_layer::transform(element)
}

/// The hidden opacity that the generators animate.
fn layer_opacity(element: &DependencyObject) -> f64 {
    match element.get_value(layer_opacity_property(element)) {
        Value::F64(value) => value,
        other => panic!("the hidden opacity is a number, not {other:?}"),
    }
}

/// The origin of the hidden transform.
fn layer_origin(element: &DependencyObject) -> (f64, f64) {
    let property = theme_layer::transform_origin_property(element).expect("a number");
    match element.get_value(property) {
        Value::Struct(StructValue::Point(point)) => (point.x, point.y),
        other => panic!("the origin is a point, not {other:?}"),
    }
}

fn base_type_index(animation: &DependencyObject) -> u32 {
    // The API-model base chain is the type's declared base (Timeline).
    metadata_api::bases(animation.type_index())
        .next()
        .map_or(0, |base| base.0)
}

fn generate(
    storyboard_id: u32,
    target_id: u32,
    only_generate_steady_state: bool,
    start_offset: (f32, f32),
    destination_offset: (f32, f32),
    border: &Strong<DependencyObject>,
) -> Strong<DependencyObject> {
    let storyboard = Storyboard::create();
    ThemeGenerator::add_timelines_for_theme_animation(
        storyboard_id,
        target_id,
        None,
        Some(border),
        only_generate_steady_state,
        start_offset,
        destination_offset,
        &storyboard,
    );
    storyboard
}

fn create_helper(
    border: &Strong<DependencyObject>,
    only_generate_steady_state: bool,
) -> (Strong<DependencyObject>, ThemeGeneratorHelper) {
    let storyboard = Storyboard::create();
    let mut helper = ThemeGeneratorHelper::new(
        (0.0, 0.0),
        (0.0, 0.0),
        None,
        Some(border),
        only_generate_steady_state,
        &storyboard,
    );
    helper.initialize();
    (storyboard, helper)
}

fn single_double(storyboard: &DependencyObject) -> Strong<DependencyObject> {
    let children = Storyboard::children(storyboard);
    assert_eq!(children.len(), 1, "expected one timeline");
    children.into_iter().next().expect("timeline")
}

fn key_frames(animation: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    let collection = DoubleAnimationUsingKeyFrames::key_frames(animation).expect("key frames");
    uno_anim::key_frame_collection::frames(&collection)
}

fn object_key_frames(animation: &DependencyObject) -> Vec<Strong<DependencyObject>> {
    let collection = ObjectAnimationUsingKeyFrames::key_frames(animation).expect("key frames");
    uno_anim::key_frame_collection::frames(&collection)
}

fn key_frame_value(frame: &DependencyObject) -> f64 {
    match frame.get_value(PropertyIndex(PROP_DOUBLEKEYFRAME_VALUE)) {
        Value::F64(value) => value,
        _ => panic!("key frame has no f64 value"),
    }
}

fn key_time_ms(frame: &DependencyObject) -> i64 {
    uno_anim::key_frame::key_time_ticks(frame).expect("key time") / 10_000
}

fn is_type(frame: &DependencyObject, ty: u32) -> bool {
    metadata_api::is_assignable_from(TypeIndex(ty), frame.type_index())
}

/// Spline control points round-trip through `f32` (as WinUI's `TimingFunctionDescription`
/// holds `XFLOAT` points); compare with a tolerance.
fn assert_point(actual: Point, x: f64, y: f64) {
    assert!(
        (actual.x - x).abs() < 1e-6 && (actual.y - y).abs() < 1e-6,
        "expected ({x}, {y}), got ({}, {})",
        actual.x,
        actual.y
    );
}

fn begin_time_ms(timeline: &DependencyObject) -> i64 {
    match timeline.get_value(PropertyIndex(PROP_TIMELINE_BEGINTIME)) {
        Value::Struct(StructValue::TimeSpan(ticks)) => ticks / 10_000,
        _ => 0,
    }
}

fn is_theme_generated(animation: &DependencyObject) -> bool {
    let property = if is_type(animation, TYPE_OBJECTANIMATIONUSINGKEYFRAMES) {
        PROP_OBJECTANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION
    } else {
        PROP_DOUBLEANIMATIONUSINGKEYFRAMES_ENABLEDEPENDENTANIMATION
    };
    matches!(animation.get_value(PropertyIndex(property)), Value::Bool(true))
}

// ---- Given_ThemeAnimation: reparented to Timeline ------------------------------------------

#[test]
fn when_fade_in_theme_animation_reparented_to_timeline() {
    let animation = FadeInThemeAnimation::create();
    assert_eq!(base_type_index(&animation), TYPE_TIMELINE);
    assert_ne!(base_type_index(&animation), TYPE_DOUBLEANIMATION);
    // The vtable chains to the uno-anim Timeline base too (SpeedRatio validation).
    assert_eq!(
        FadeInThemeAnimation::class_vtable()
            .base
            .expect("base")
            .type_index,
        TypeIndex(TYPE_TIMELINE)
    );
}

#[test]
fn when_fade_out_theme_animation_reparented_to_timeline() {
    let animation = FadeOutThemeAnimation::create();
    assert_eq!(base_type_index(&animation), TYPE_TIMELINE);
    assert_ne!(base_type_index(&animation), TYPE_DOUBLEANIMATION);
    assert_eq!(
        FadeOutThemeAnimation::class_vtable()
            .base
            .expect("base")
            .type_index,
        TypeIndex(TYPE_TIMELINE)
    );
}

// ---- Given_ThemeAnimation: FadeIn/FadeOut animate Opacity ----------------------------------

#[test]
fn when_fade_in_theme_animation_animates_opacity() {
    let scene = Scene::new();
    let border = border_with_layer_opacity(&scene, 0.0);

    let animation = FadeInThemeAnimation::create();
    let storyboard = begin(&animation, &border);
    scene.frame(0);
    assert_eq!(layer_opacity(&border), 0.0, "fade-in starts at the base opacity");
    scene.frame(167);
    assert!(
        (layer_opacity(&border) - 1.0).abs() < 0.001,
        "fade-in ends at 1.0, got {}",
        layer_opacity(&border)
    );
    assert!(border.is_animated(layer_opacity_property(&border)));

    Storyboard::stop(&storyboard).expect("stop");
    scene.frame(200);
    assert_eq!(layer_opacity(&border), 0.0, "stopping restores the base value");
}

#[test]
fn when_fade_out_theme_animation_animates_opacity() {
    let scene = Scene::new();
    let border = border_with_layer_opacity(&scene, 1.0);

    let animation = FadeOutThemeAnimation::create();
    let storyboard = begin(&animation, &border);
    scene.frame(0);
    assert_eq!(layer_opacity(&border), 1.0, "fade-out starts at the base opacity");
    scene.frame(167);
    assert!(
        layer_opacity(&border).abs() < 0.001,
        "fade-out ends at 0.0, got {}",
        layer_opacity(&border)
    );

    Storyboard::stop(&storyboard).expect("stop");
    scene.frame(200);
    assert_eq!(layer_opacity(&border), 1.0, "stopping restores the base value");
}

// ---- Tracer: fade on the fake clock + offset translate on CompositeTransform ----------------

#[test]
fn tracer_fade_in_theme_animation_fades_opacity_on_the_fake_clock() {
    let scene = Scene::new();
    let border = border_with_layer_opacity(&scene, 0.0);

    let animation = FadeInThemeAnimation::create();
    let storyboard = begin(&animation, &border);

    scene.frame(1_000);
    assert_eq!(layer_opacity(&border), 0.0);
    scene.frame(1_083);
    let mid = layer_opacity(&border);
    assert!(
        mid > 0.3 && mid < 0.7,
        "fade-in should be mid-way at 83ms, got {mid}"
    );
    scene.frame(1_167);
    assert!((layer_opacity(&border) - 1.0).abs() < 0.001);
    assert_eq!(
        Storyboard::get_current_state(&storyboard),
        uno_anim::ClockState::Filling
    );

    // FadeOut reverses from the animated (local) base value.
    let out = FadeOutThemeAnimation::create();
    let _storyboard = begin(&out, &border);
    scene.frame(2_000);
    assert!((layer_opacity(&border) - 1.0).abs() < 0.001);
    scene.frame(2_167);
    assert!(layer_opacity(&border).abs() < 0.001);
}

#[test]
fn tracer_from_offset_translates_the_composite_transform() {
    let scene = Scene::new();
    let border = border_with_layer_opacity(&scene, 1.0);

    let storyboard = generate(
        TAS_DRAGBETWEENENTER,
        TA_DRAGBETWEENENTER_AFFECTED,
        false,
        (10.0, 20.0),
        (0.0, 0.0),
        &border,
    );
    let transform = layer_transform(&border);
    assert_eq!(transform.type_index(), TypeIndex(TYPE_COMPOSITETRANSFORM));
    let _ = CompositeTransform::class_vtable();

    let child = Storyboard::children(&storyboard)
        .into_iter()
        .next()
        .expect("translate animation");
    let target = Storyboard::target(&child).expect("target");
    assert!(target.ptr_eq(&transform));
    assert_eq!(
        Storyboard::target_property_index(&child),
        Some(PropertyIndex(PROP_COMPOSITETRANSFORM_TRANSLATEX))
    );

    Storyboard::begin(&storyboard).expect("begin");
    scene.frame(0);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX),
        10.0
    );
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        20.0
    );
    scene.frame(100);
    let mid_x = f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX);
    assert!(mid_x > 0.0 && mid_x < 10.0, "mid translate {mid_x}");
    scene.frame(200);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX),
        0.0
    );
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        0.0
    );
}

// ---- The remaining model theme animations --------------------------------------------------

#[test]
fn when_pop_in_translates_from_offset_and_fades() {
    let scene = Scene::new();
    let border = border();
    let animation = PopInThemeAnimation::create();
    let _storyboard = begin(&animation, &border);
    let transform = layer_transform(&border);
    scene.frame(0);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX),
        40.0,
        "PopIn's default FromHorizontalOffset is 40"
    );
    assert_eq!(layer_opacity(&border), 0.0);
    scene.frame(167);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX),
        0.0
    );
    assert!((layer_opacity(&border) - 1.0).abs() < 0.001);
}

#[test]
fn when_pop_out_fades_out() {
    let scene = Scene::new();
    let border = border();
    let animation = PopOutThemeAnimation::create();
    let _storyboard = begin(&animation, &border);
    scene.frame(0);
    assert!((layer_opacity(&border) - 1.0).abs() < 0.001);
    scene.frame(167);
    assert!(layer_opacity(&border).abs() < 0.001);
}

#[test]
fn when_pointer_down_and_pointer_up_scale_the_composite_transform() {
    let scene = Scene::new();
    let border = border();
    scene.host(&border);
    scene.frame(0); // layout so the element has an actual size

    let down = PointerDownThemeAnimation::create();
    let _storyboard = begin(&down, &border);
    let transform = layer_transform(&border);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_CENTERX),
        25.0
    );
    scene.frame(0);
    scene.frame(20);
    let mid = f64_property(&transform, PROP_COMPOSITETRANSFORM_SCALEX);
    assert!(mid < 1.0 && mid > 0.97, "scale mid-way down: {mid}");
    scene.frame(200);
    assert!(
        (f64_property(&transform, PROP_COMPOSITETRANSFORM_SCALEX) - 0.97).abs() < 0.001
    );

    let up = PointerUpThemeAnimation::create();
    let _storyboard = begin(&up, &border);
    scene.frame(200);
    scene.frame(550);
    assert!(
        (f64_property(&transform, PROP_COMPOSITETRANSFORM_SCALEX) - 1.0).abs() < 0.001
    );
    assert_eq!(
        border.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM)),
        Value::Null,
        "nothing touched RenderTransform"
    );
}

#[test]
fn when_reposition_translates_from_offset() {
    let scene = Scene::new();
    let border = border();
    let animation = RepositionThemeAnimation::create();
    support::set_f64(
        &animation,
        PROP_REPOSITIONTHEMEANIMATION_FROMHORIZONTALOFFSET,
        15.0,
    );
    support::set_f64(
        &animation,
        PROP_REPOSITIONTHEMEANIMATION_FROMVERTICALOFFSET,
        -5.0,
    );
    let _storyboard = begin(&animation, &border);
    let transform = layer_transform(&border);
    scene.frame(0);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX),
        15.0
    );
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        -5.0
    );
    scene.frame(200);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX),
        0.0
    );
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        0.0
    );
}

#[test]
fn when_drag_item_scales_and_fades() {
    let scene = Scene::new();
    let border = border();
    let animation = DragItemThemeAnimation::create();
    let _storyboard = begin(&animation, &border);
    let transform = layer_transform(&border);
    scene.frame(0);
    scene.frame(240);
    assert!(
        (f64_property(&transform, PROP_COMPOSITETRANSFORM_SCALEX) - 1.05).abs() < 0.001
    );
    assert!((f64_property(&transform, PROP_COMPOSITETRANSFORM_SCALEY) - 1.05).abs() < 0.001);
    assert!((layer_opacity(&border) - 0.65).abs() < 0.001);
    assert_eq!(
        layer_origin(&border),
        (0.5, 0.5)
    );
}

#[test]
fn when_drag_over_translates_in_the_direction() {
    let scene = Scene::new();
    let border = border();
    let animation = DragOverThemeAnimation::create();
    support::set_f64(&animation, PROP_DRAGOVERTHEMEANIMATION_TOOFFSET, 30.0);
    support::set_enum(
        &animation,
        PROP_DRAGOVERTHEMEANIMATION_DIRECTION,
        2, // Right
    );
    let _storyboard = begin(&animation, &border);
    let transform = layer_transform(&border);
    scene.frame(0);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX),
        0.0
    );
    scene.frame(200);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX),
        30.0
    );
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        0.0
    );
}

#[test]
fn when_drill_in_scales_and_fades_entrance_and_exit() {
    let scene = Scene::new();
    let entrance = border();
    let exit = border();
    let animation = DrillInThemeAnimation::create();
    set_object(
        &animation,
        PROP_DRILLINTHEMEANIMATION_ENTRANCETARGET,
        &entrance,
    );
    set_object(&animation, PROP_DRILLINTHEMEANIMATION_EXITTARGET, &exit);
    let _storyboard = begin(&animation, &entrance);
    let entrance_transform = layer_transform(&entrance);
    let exit_transform = layer_transform(&exit);

    scene.frame(0);
    assert_eq!(f64_property(&exit_transform, PROP_COMPOSITETRANSFORM_SCALEX), 1.0);
    assert_eq!(layer_opacity(&exit), 1.0);
    assert!((f64_property(&entrance_transform, PROP_COMPOSITETRANSFORM_SCALEX) - 0.94).abs() < 0.001);
    assert_eq!(layer_opacity(&entrance), 0.0);
    assert_eq!(
        layer_origin(&entrance),
        (0.5, 0.5)
    );

    scene.frame(100);
    assert!((f64_property(&exit_transform, PROP_COMPOSITETRANSFORM_SCALEX) - 1.04).abs() < 0.001);
    assert_eq!(layer_opacity(&exit), 0.0);

    scene.frame(533);
    assert!((layer_opacity(&entrance) - 1.0).abs() < 0.001);
    scene.frame(983);
    assert!((f64_property(&entrance_transform, PROP_COMPOSITETRANSFORM_SCALEX) - 1.0).abs() < 0.001);
}

#[test]
fn when_drill_out_scales_and_fades_entrance_and_exit() {
    let scene = Scene::new();
    let entrance = border();
    let exit = border();
    let animation = DrillOutThemeAnimation::create();
    set_object(
        &animation,
        PROP_DRILLOUTTHEMEANIMATION_ENTRANCETARGET,
        &entrance,
    );
    set_object(&animation, PROP_DRILLOUTTHEMEANIMATION_EXITTARGET, &exit);
    let _storyboard = begin(&animation, &entrance);
    let entrance_transform = layer_transform(&entrance);
    let exit_transform = layer_transform(&exit);

    scene.frame(0);
    assert!((f64_property(&entrance_transform, PROP_COMPOSITETRANSFORM_SCALEX) - 1.06).abs() < 0.001);
    assert_eq!(layer_opacity(&entrance), 0.0);
    scene.frame(100);
    assert!((f64_property(&exit_transform, PROP_COMPOSITETRANSFORM_SCALEX) - 0.96).abs() < 0.001);
    assert_eq!(layer_opacity(&exit), 0.0);
    scene.frame(533);
    assert!((f64_property(&entrance_transform, PROP_COMPOSITETRANSFORM_SCALEX) - 1.0).abs() < 0.001);
    assert!((layer_opacity(&entrance) - 1.0).abs() < 0.001);
}

#[test]
fn when_drop_target_item_scales() {
    let scene = Scene::new();
    let border = border();
    let animation = DropTargetItemThemeAnimation::create();
    let _storyboard = begin(&animation, &border);
    let transform = layer_transform(&border);
    scene.frame(0);
    scene.frame(240);
    assert!(
        (f64_property(&transform, PROP_COMPOSITETRANSFORM_SCALEX) - 0.95).abs() < 0.001
    );
    assert!((f64_property(&transform, PROP_COMPOSITETRANSFORM_SCALEY) - 0.95).abs() < 0.001);
}

#[test]
fn when_split_open_runs_background_content_and_faceplate() {
    let scene = Scene::new();
    let opened = border();
    let content = border();
    let closed = border();
    let animation = SplitOpenThemeAnimation::create();
    set_object(&animation, PROP_SPLITOPENTHEMEANIMATION_OPENEDTARGET, &opened);
    set_object(&animation, PROP_SPLITOPENTHEMEANIMATION_CONTENTTARGET, &content);
    set_object(&animation, PROP_SPLITOPENTHEMEANIMATION_CLOSEDTARGET, &closed);
    support::set_f64(&animation, PROP_SPLITOPENTHEMEANIMATION_OPENEDLENGTH, 200.0);
    support::set_f64(&animation, PROP_SPLITOPENTHEMEANIMATION_OFFSETFROMCENTER, 0.0);
    support::set_f64(
        &animation,
        PROP_SPLITOPENTHEMEANIMATION_CONTENTTRANSLATIONOFFSET,
        20.0,
    );
    support::set_enum(
        &animation,
        PROP_SPLITOPENTHEMEANIMATION_CONTENTTRANSLATIONDIRECTION,
        1, // Top
    );

    let _storyboard = begin(&animation, &opened);
    let storyboard = generated(&animation);
    assert_eq!(Storyboard::children(&storyboard).len(), 5);
    let clip_scale = Storyboard::children(&storyboard)[0].clone();
    let clip_transform = Storyboard::target(&clip_scale).expect("clip transform");
    let content_transform = layer_transform(&content);

    scene.frame(0);
    assert_eq!(layer_opacity(&opened), 1.0);
    assert_eq!(
        f64_property(&content_transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        -20.0
    );
    assert_eq!(layer_opacity(&closed), 1.0);
    assert!((f64_property(&clip_transform, PROP_COMPOSITETRANSFORM_SCALEY) - 0.5).abs() < 0.001);

    scene.frame(83);
    assert!((layer_opacity(&closed) - 0.5).abs() < 0.001);
    scene.frame(250);
    assert_eq!(
        f64_property(&content_transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        0.0
    );
    assert!((f64_property(&clip_transform, PROP_COMPOSITETRANSFORM_SCALEY) - 1.0).abs() < 0.001);
}

#[test]
fn when_split_close_runs_background_content_and_faceplate() {
    let scene = Scene::new();
    let opened = border();
    let content = border();
    let closed = border();
    let animation = SplitCloseThemeAnimation::create();
    set_object(&animation, PROP_SPLITCLOSETHEMEANIMATION_OPENEDTARGET, &opened);
    set_object(&animation, PROP_SPLITCLOSETHEMEANIMATION_CONTENTTARGET, &content);
    set_object(&animation, PROP_SPLITCLOSETHEMEANIMATION_CLOSEDTARGET, &closed);
    support::set_f64(&animation, PROP_SPLITCLOSETHEMEANIMATION_OPENEDLENGTH, 200.0);
    support::set_f64(&animation, PROP_SPLITCLOSETHEMEANIMATION_OFFSETFROMCENTER, 0.0);
    support::set_f64(
        &animation,
        PROP_SPLITCLOSETHEMEANIMATION_CONTENTTRANSLATIONOFFSET,
        20.0,
    );
    support::set_enum(
        &animation,
        PROP_SPLITCLOSETHEMEANIMATION_CONTENTTRANSLATIONDIRECTION,
        1, // Top
    );

    let _storyboard = begin(&animation, &opened);
    let storyboard = generated(&animation);
    assert_eq!(Storyboard::children(&storyboard).len(), 6);
    let clip_scale = Storyboard::children(&storyboard)[0].clone();
    let clip_transform = Storyboard::target(&clip_scale).expect("clip transform");
    let content_transform = layer_transform(&content);

    scene.frame(0);
    assert_eq!(layer_opacity(&opened), 1.0);
    assert_eq!(layer_opacity(&content), 1.0);
    assert_eq!(layer_opacity(&closed), 0.0);
    assert!((f64_property(&clip_transform, PROP_COMPOSITETRANSFORM_SCALEY) - 1.0).abs() < 0.001);

    scene.frame(167);
    assert!(layer_opacity(&opened).abs() < 0.001);
    assert!(layer_opacity(&content).abs() < 0.001);
    assert!((layer_opacity(&closed) - 1.0).abs() < 0.001);
    assert_eq!(
        f64_property(&content_transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        -20.0
    );
    assert!((f64_property(&clip_transform, PROP_COMPOSITETRANSFORM_SCALEY) - 0.15).abs() < 0.001);
}

#[test]
fn when_swipe_back_translates_from_offset() {
    let scene = Scene::new();
    let border = border();
    let animation = SwipeBackThemeAnimation::create();
    let _storyboard = begin(&animation, &border);
    let transform = layer_transform(&border);
    scene.frame(0);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        10.0,
        "SwipeBack's default FromVerticalOffset is 10"
    );
    scene.frame(200);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        0.0
    );
}

#[test]
fn when_swipe_hint_translates_down_and_back() {
    let scene = Scene::new();
    let border = border();
    let animation = SwipeHintThemeAnimation::create();
    support::set_f64(&animation, PROP_SWIPEHINTTHEMEANIMATION_TOHORIZONTALOFFSET, 0.0);
    support::set_f64(&animation, PROP_SWIPEHINTTHEMEANIMATION_TOVERTICALOFFSET, 10.0);
    let _storyboard = begin(&animation, &border);
    let transform = layer_transform(&border);
    scene.frame(0);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        0.0
    );
    scene.frame(300);
    assert!((f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY) - 10.0).abs() < 0.001);
    scene.frame(600);
    assert!(f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY).abs() < 0.001);
}

#[test]
fn when_theme_animation_target_name_resolves_through_the_namescope() {
    let scene = Scene::new();
    let border = border_with_layer_opacity(&scene, 0.0);
    // A page scope owns the name; the theme animation sits in the template/page scope.
    let page = uno_element::UserControl::create();
    scene.host(&page);
    uno_element::register_name(&page, "fade_target", &border).expect("register name");
    let animation = FadeInThemeAnimation::create();
    let storyboard = Storyboard::create();
    storyboard.set_parent(Some(&page));
    Storyboard::add_child(&storyboard, &animation).expect("child");
    animation
        .set_value(
            PropertyIndex(PROP_FADEINTHEMEANIMATION_TARGETNAME),
            Value::Str("fade_target".into()),
        )
        .expect("target name");
    Storyboard::begin(&storyboard).expect("begin by name");
    scene.frame(0);
    scene.frame(167);
    assert!((layer_opacity(&border) - 1.0).abs() < 0.001);

    let missing = FadeOutThemeAnimation::create();
    let storyboard = Storyboard::create();
    storyboard.set_parent(Some(&page));
    Storyboard::add_child(&storyboard, &missing).expect("child");
    missing
        .set_value(
            PropertyIndex(PROP_FADEOUTTHEMEANIMATION_TARGETNAME),
            Value::Str("missing_target".into()),
        )
        .expect("target name");
    assert_eq!(
        Storyboard::begin(&storyboard),
        Err(StoryboardError::InvalidTarget("missing_target".into()))
    );
}

// ---- Given_ThemeGeneratorHelper ------------------------------------------------------------

#[test]
fn when_easing_null_key_frame_is_discrete() {
    let border = border();
    let (storyboard, mut helper) = create_helper(&border, false);
    let opacity = helper.opacity_property_name();
    helper.register_key_frame(opacity, 0.5, 0, 100, None);

    let timeline = single_double(&storyboard);
    let frames = key_frames(&timeline);
    assert_eq!(frames.len(), 1);
    assert!(is_type(&frames[0], TYPE_DISCRETEDOUBLEKEYFRAME));
    assert_eq!(key_frame_value(&frames[0]), 0.5);
    assert_eq!(key_time_ms(&frames[0]), 100);
    // Adapted: the element carries the hidden opacity of its theme layer itself.
    let target = Storyboard::target(&timeline).expect("target");
    assert!(target.ptr_eq(&border));
    assert_eq!(
        Storyboard::target_property_index(&timeline),
        theme_layer::opacity_property(&border)
    );
    // Adapted: WinUI's IsThemeGenerated flag is modelled by the dependent opt-in.
    assert!(is_theme_generated(&timeline));
}

#[test]
fn when_easing_linear_key_frame_is_linear() {
    let border = border();
    let (storyboard, mut helper) = create_helper(&border, false);
    let opacity = helper.opacity_property_name();
    helper.register_key_frame(opacity, 0.5, 0, 100, Some(TimingFunction::default()));
    let timeline = single_double(&storyboard);
    assert!(is_type(&key_frames(&timeline)[0], TYPE_LINEARDOUBLEKEYFRAME));
}

#[test]
fn when_easing_curve_key_frame_is_spline_from_inner_control_points() {
    let border = border();
    let (storyboard, mut helper) = create_helper(&border, false);
    let curve = TimingFunction {
        cp2: (0.1, 0.9),
        cp3: (0.2, 1.0),
    };
    let scale_x = helper.scale_x_property_name();
    helper.register_key_frame(scale_x, 2.0, 0, 100, Some(curve));

    let timeline = single_double(&storyboard);
    let frame = &key_frames(&timeline)[0];
    assert!(is_type(frame, TYPE_SPLINEDOUBLEKEYFRAME));
    let spline = SplineDoubleKeyFrame::key_spline(frame).expect("key spline");
    assert_point(KeySpline::control_point1(&spline), 0.1, 0.9);
    assert_point(KeySpline::control_point2(&spline), 0.2, 1.0);
    let target = Storyboard::target(&timeline).expect("target");
    let transform = layer_transform(&border);
    assert!(target.ptr_eq(&transform));
    assert_eq!(
        Storyboard::target_property_index(&timeline),
        Some(PropertyIndex(PROP_COMPOSITETRANSFORM_SCALEX))
    );
}

#[test]
fn when_steady_state_keeps_only_last_key_frame_at_zero() {
    let border = border();
    let (storyboard, mut helper) = create_helper(&border, true);
    let curve = TimingFunction {
        cp2: (0.1, 0.9),
        cp3: (0.2, 1.0),
    };
    let tx = helper.translate_x_property_name();
    helper.register_key_frame(tx, 10.0, 50, 0, Some(curve));
    helper.register_key_frame(tx, 20.0, 50, 200, Some(curve));

    let timeline = single_double(&storyboard);
    let frame = &key_frames(&timeline)[0];
    assert!(is_type(frame, TYPE_LINEARDOUBLEKEYFRAME));
    assert_eq!(key_frame_value(frame), 20.0);
    assert_eq!(key_time_ms(frame), 0);
    assert_eq!(begin_time_ms(&timeline), 0, "steady state never offsets the timeline");
}

#[test]
fn when_first_key_frame_has_begin_time_timeline_starts_then() {
    let border = border();
    let (storyboard, mut helper) = create_helper(&border, false);
    let curve = TimingFunction {
        cp2: (0.1, 0.9),
        cp3: (0.2, 1.0),
    };
    let tx = helper.translate_x_property_name();
    helper.register_key_frame(tx, 10.0, 100, 0, Some(curve));
    helper.register_key_frame(tx, 20.0, 100, 200, Some(curve));

    let timeline = single_double(&storyboard);
    assert_eq!(begin_time_ms(&timeline), 100);
    let times: Vec<i64> = key_frames(&timeline)
        .iter()
        .map(|frame| key_time_ms(frame))
        .collect();
    assert_eq!(times, vec![0, 200]);
}

#[test]
fn when_same_property_registered_twice_one_timeline() {
    let border = border();
    let (storyboard, mut helper) = create_helper(&border, false);
    let curve = TimingFunction {
        cp2: (0.1, 0.9),
        cp3: (0.2, 1.0),
    };
    let clip_x = helper.clip_translate_x_property_name();
    let clip_y = helper.clip_translate_y_property_name();
    helper.register_key_frame(clip_x, 0.0, 0, 0, Some(curve));
    helper.register_key_frame(clip_x, 5.0, 0, 100, Some(curve));
    helper.register_key_frame(clip_y, 5.0, 0, 100, Some(curve));

    let children = Storyboard::children(&storyboard);
    assert_eq!(children.len(), 2);
    let x = &children[0];
    assert_eq!(key_frames(x).len(), 2);
    assert_eq!(
        Storyboard::target_property_index(x),
        Some(PropertyIndex(PROP_COMPOSITETRANSFORM_TRANSLATEX))
    );
    assert_eq!(
        Storyboard::target_property_index(&children[1]),
        Some(PropertyIndex(PROP_COMPOSITETRANSFORM_TRANSLATEY))
    );
}

#[test]
fn when_fade_in() {
    let border = border();
    let storyboard = generate(TAS_FADEIN, TA_FADEIN_SHOWN, false, (0.0, 0.0), (0.0, 0.0), &border);
    for timeline in Storyboard::children(&storyboard) {
        assert!(is_theme_generated(&timeline));
    }
    let opacity = single_double(&storyboard);
    let target = Storyboard::target(&opacity).expect("target");
    assert!(target.ptr_eq(&border));
    assert_eq!(
        Storyboard::target_property_index(&opacity),
        theme_layer::opacity_property(&border)
    );
    let frame = &key_frames(&opacity)[0];
    assert!(is_type(frame, TYPE_LINEARDOUBLEKEYFRAME));
    assert_eq!(key_frame_value(frame), 1.0);
    assert_eq!(key_time_ms(frame), 167);
}

#[test]
fn when_fade_out() {
    let border = border();
    let storyboard = generate(TAS_FADEOUT, TA_FADEOUT_HIDDEN, false, (0.0, 0.0), (0.0, 0.0), &border);
    for timeline in Storyboard::children(&storyboard) {
        assert!(is_theme_generated(&timeline));
    }
    let opacity = single_double(&storyboard);
    let frame = &key_frames(&opacity)[0];
    assert!(is_type(frame, TYPE_LINEARDOUBLEKEYFRAME));
    assert_eq!(key_frame_value(frame), 0.0);
    assert_eq!(key_time_ms(frame), 167);
}

#[test]
fn when_drag_source_start_drag_source() {
    let border = border();
    let storyboard = generate(
        TAS_DRAGSOURCESTART,
        TA_DRAGSOURCESTART_DRAGSOURCE,
        false,
        (0.0, 0.0),
        (0.0, 0.0),
        &border,
    );
    let children = Storyboard::children(&storyboard);
    assert_eq!(children.len(), 4);
    for timeline in &children {
        assert!(is_theme_generated(timeline));
    }
    assert_origin(&children[0], &border, (0.5, 0.5));
    assert_scale(&storyboard, &border, 1.05);

    let opacity = &children[3];
    let target = Storyboard::target(opacity).expect("target");
    assert!(target.ptr_eq(&border));
    assert_eq!(
        Storyboard::target_property_index(opacity),
        theme_layer::opacity_property(&border)
    );
    assert_curve_key_frame(&key_frames(opacity)[0], 0.65, 240);
}

#[test]
fn when_drag_source_start_affected() {
    let border = border();
    let storyboard = generate(
        TAS_DRAGSOURCESTART,
        TA_DRAGSOURCESTART_AFFECTED,
        false,
        (0.0, 0.0),
        (0.0, 0.0),
        &border,
    );
    let children = Storyboard::children(&storyboard);
    assert_eq!(children.len(), 3);
    assert_origin(&children[0], &border, (0.5, 0.5));
    assert_scale(&storyboard, &border, 0.95);
}

#[test]
fn when_drag_between_translates_to_destination() {
    let border = border();
    let storyboard = generate(
        TAS_DRAGBETWEENENTER,
        TA_DRAGBETWEENENTER_AFFECTED,
        false,
        (1.0, 2.0),
        (30.0, 40.0),
        &border,
    );
    let children = Storyboard::children(&storyboard);
    assert_eq!(children.len(), 2);
    let x = &children[0];
    let y = &children[1];
    let transform = layer_transform(&border);
    assert!(Storyboard::target(x).expect("x target").ptr_eq(&transform));
    assert_eq!(
        Storyboard::target_property_index(x),
        Some(PropertyIndex(PROP_COMPOSITETRANSFORM_TRANSLATEX))
    );
    assert_eq!(
        Storyboard::target_property_index(y),
        Some(PropertyIndex(PROP_COMPOSITETRANSFORM_TRANSLATEY))
    );
    assert_curve_key_frame(&key_frames(x)[0], 1.0, 0);
    assert_curve_key_frame(&key_frames(x)[1], 30.0, 200);
    assert_curve_key_frame(&key_frames(y)[0], 2.0, 0);
    assert_curve_key_frame(&key_frames(y)[1], 40.0, 200);
}

#[test]
fn when_steady_state_pvl_keeps_end_value_at_zero() {
    let border = border();
    let storyboard = generate(
        TAS_DRAGBETWEENENTER,
        TA_DRAGBETWEENENTER_AFFECTED,
        true,
        (0.0, 0.0),
        (30.0, 40.0),
        &border,
    );
    let children = Storyboard::children(&storyboard);
    let x = &children[0];
    let frame = &key_frames(x)[0];
    assert!(is_type(frame, TYPE_LINEARDOUBLEKEYFRAME));
    assert_eq!(key_frame_value(frame), 30.0);
    assert_eq!(key_time_ms(frame), 0);
}

#[test]
fn when_origin_set_twice_only_first_is_kept() {
    let border = border();
    let (storyboard, mut helper) = create_helper(&border, false);
    helper.set_2d_transform_origin_values((0.5, 0.5));
    helper.set_2d_transform_origin_values((1.0, 1.0));
    helper.set_clip_origin_values((0.25, 0.75));
    helper.set_clip_origin_values((1.0, 1.0));

    // Adapted: nothing animates the origin of the clip, so the helper writes it on the theme
    // layer at once instead of producing a second timeline.
    let children = Storyboard::children(&storyboard);
    assert_eq!(children.len(), 1);
    assert_eq!(theme_layer::clip_origin(&border), (0.25, 0.75));
    assert_origin(&children[0], &border, (0.5, 0.5));
}

#[test]
fn when_origin_storyboard_begins_value_applies_and_reverts_on_stop() {
    let scene = Scene::new();
    let border = border();
    scene.host(&border);
    let (storyboard, mut helper) = create_helper(&border, false);
    helper.set_2d_transform_origin_values((0.5, 0.5));

    Storyboard::begin(&storyboard).expect("begin");
    // Adapted: the 04-03 engine writes key-frame values on the first tick, not synchronously
    // inside Begin (WinUI's zero-duration key frame writes during Begin).
    scene.frame(0);
    assert_eq!(
        layer_origin(&border),
        (0.5, 0.5),
        "applied on the first tick"
    );
    scene.frame(100);
    assert_eq!(
        layer_origin(&border),
        (0.5, 0.5),
        "held after the zero duration"
    );

    Storyboard::stop(&storyboard).expect("stop");
    scene.frame(200);
    assert_eq!(
        layer_origin(&border),
        (0.0, 0.0),
        "stopping restores the default origin"
    );
}

#[test]
fn when_drag_source_start_runs_to_end_and_reverts_on_stop() {
    let scene = Scene::new();
    let border = border();
    scene.host(&border);
    let storyboard = generate(
        TAS_DRAGSOURCESTART,
        TA_DRAGSOURCESTART_DRAGSOURCE,
        false,
        (0.0, 0.0),
        (0.0, 0.0),
        &border,
    );
    let transform = layer_transform(&border);

    Storyboard::begin(&storyboard).expect("begin");
    scene.frame(0);
    scene.frame(600);
    assert!((f64_property(&transform, PROP_COMPOSITETRANSFORM_SCALEX) - 1.05).abs() < 0.001);
    assert!((f64_property(&transform, PROP_COMPOSITETRANSFORM_SCALEY) - 1.05).abs() < 0.001);
    assert!((layer_opacity(&border) - 0.65).abs() < 0.001);
    assert_eq!(
        layer_origin(&border),
        (0.5, 0.5)
    );

    Storyboard::stop(&storyboard).expect("stop");
    scene.frame(700);
    assert!((f64_property(&transform, PROP_COMPOSITETRANSFORM_SCALEX) - 1.0).abs() < 0.001);
    assert!((layer_opacity(&border) - 1.0).abs() < 0.001);
    assert_eq!(
        layer_origin(&border),
        (0.0, 0.0)
    );
}

fn assert_origin(timeline: &DependencyObject, border: &Strong<DependencyObject>, origin: (f64, f64)) {
    let target = Storyboard::target(timeline).expect("origin target");
    assert!(target.ptr_eq(border));
    assert_eq!(
        Storyboard::target_property_index(timeline),
        theme_layer::transform_origin_property(border)
    );
    assert_eq!(
        timeline.get_value(PropertyIndex(PROP_TIMELINE_DURATION)),
        Value::Struct(StructValue::Duration(Duration::TimeSpan(0)))
    );
    let frames = object_key_frames(timeline);
    assert_eq!(frames.len(), 1);
    assert!(is_type(&frames[0], TYPE_DISCRETEOBJECTKEYFRAME));
    assert_eq!(key_time_ms(&frames[0]), 0);
    match frames[0].get_value(PropertyIndex(PROP_OBJECTKEYFRAME_VALUE)) {
        Value::Struct(StructValue::Point(point)) => {
            assert_eq!((point.x, point.y), origin);
        }
        _ => panic!("origin key frame value is not a Point"),
    }
}

fn assert_scale(storyboard: &DependencyObject, border: &Strong<DependencyObject>, scale: f64) {
    let children = Storyboard::children(storyboard);
    let transform = layer_transform(border);
    let scale_x = &children[1];
    let scale_y = &children[2];
    assert!(Storyboard::target(scale_x).expect("scale x").ptr_eq(&transform));
    assert!(Storyboard::target(scale_y).expect("scale y").ptr_eq(&transform));
    assert_eq!(
        Storyboard::target_property_index(scale_x),
        Some(PropertyIndex(PROP_COMPOSITETRANSFORM_SCALEX))
    );
    assert_eq!(
        Storyboard::target_property_index(scale_y),
        Some(PropertyIndex(PROP_COMPOSITETRANSFORM_SCALEY))
    );
    assert_curve_key_frame(&key_frames(scale_x)[0], scale, 240);
    assert_curve_key_frame(&key_frames(scale_y)[0], scale, 240);
}

fn assert_curve_key_frame(frame: &DependencyObject, value: f64, key_time_ms_expected: i64) {
    assert!(is_type(frame, TYPE_SPLINEDOUBLEKEYFRAME));
    assert!(
        (key_frame_value(frame) - value).abs() < 1e-6,
        "expected {value}, got {}",
        key_frame_value(frame)
    );
    assert_eq!(key_time_ms(frame), key_time_ms_expected);
    let spline = SplineDoubleKeyFrame::key_spline(frame).expect("key spline");
    assert_point(KeySpline::control_point1(&spline), 0.1, 0.9);
    assert_point(KeySpline::control_point2(&spline), 0.2, 1.0);
}

// ---- Given_ThemeGeneratedTimeline ----------------------------------------------------------

fn linear_storyboard(
    target: &Strong<DependencyObject>,
    key_frames_spec: &[(i64, f64)],
) -> Strong<DependencyObject> {
    let animation = DoubleAnimationUsingKeyFrames::create();
    let collection = DoubleAnimationUsingKeyFrames::key_frames(&animation).expect("collection");
    for (ms, value) in key_frames_spec {
        let frame = LinearDoubleKeyFrame::create();
        frame
            .set_value(
                PropertyIndex(PROP_DOUBLEKEYFRAME_KEYTIME),
                Value::Struct(StructValue::KeyTime(uno_types::KeyTime {
                    time_span_ticks: ms * 10_000,
                })),
            )
            .expect("key time");
        frame
            .set_value(PropertyIndex(PROP_DOUBLEKEYFRAME_VALUE), Value::F64(*value))
            .expect("value");
        uno_anim::key_frame_collection::add(&collection, &frame).expect("add frame");
    }
    Storyboard::set_target(&animation, target).expect("target");
    Storyboard::set_target_property(&animation, "Opacity").expect("target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("child");
    storyboard
}

fn object_storyboard(
    target: &Strong<DependencyObject>,
    value: f64,
) -> Strong<DependencyObject> {
    let animation = ObjectAnimationUsingKeyFrames::create();
    let collection = ObjectAnimationUsingKeyFrames::key_frames(&animation).expect("collection");
    let frame = uno_anim::DiscreteObjectKeyFrame::create();
    frame
        .set_value(
            PropertyIndex(PROP_OBJECTKEYFRAME_KEYTIME),
            Value::Struct(StructValue::KeyTime(uno_types::KeyTime {
                time_span_ticks: 0,
            })),
        )
        .expect("key time");
    frame
        .set_value(PropertyIndex(PROP_OBJECTKEYFRAME_VALUE), Value::F64(value))
        .expect("value");
    uno_anim::key_frame_collection::add(&collection, &frame).expect("add frame");
    Storyboard::set_target(&animation, target).expect("target");
    Storyboard::set_target_property(&animation, "Opacity").expect("target property");
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("child");
    storyboard
}

#[test]
fn when_begin_new_then_stop_old_hands_off_current_value() {
    let scene = Scene::new();
    let border = border_with_opacity(&scene, 1.0);

    let a = linear_storyboard(&border, &[(2_000, 0.2)]);
    Storyboard::begin(&a).expect("begin a");
    scene.frame(0);
    scene.frame(700);
    let mid = opacity(&border);
    assert!(
        mid > 0.25 && mid < 0.95,
        "A should be mid-run, got {mid}"
    );

    // No explicit From: B starts from the current animated value.
    let b = linear_storyboard(&border, &[(10_000, 0.2)]);
    Storyboard::begin(&b).expect("begin b");
    Storyboard::stop(&a).expect("stop a");
    // Before the next animator tick, the slot still holds the hand-off value.
    assert!(
        (opacity(&border) - mid).abs() < 0.05,
        "Opacity snapped right after the hand-off"
    );
    scene.frame(800);
    assert!((opacity(&border) - mid).abs() < 0.05);

    Storyboard::stop(&b).expect("stop b");
    scene.frame(900);
    assert!((opacity(&border) - 1.0).abs() < 0.001);
}

#[test]
fn when_key_time_zero_value_is_written_during_begin() {
    let scene = Scene::new();
    let border = border_with_opacity(&scene, 1.0);
    let storyboard = linear_storyboard(&border, &[(0, 0.4)]);
    Storyboard::begin(&storyboard).expect("begin");
    // Adapted: the 04-03 engine writes on the first tick (WinUI's theme-generated timeline
    // writes during Begin).
    scene.frame(0);
    assert!((opacity(&border) - 0.4).abs() < 0.001);
    Storyboard::stop(&storyboard).expect("stop");
    scene.frame(1);
    assert!((opacity(&border) - 1.0).abs() < 0.001);
}

#[test]
fn when_non_owner_stops_value_is_kept() {
    let scene = Scene::new();
    let border = border_with_opacity(&scene, 1.0);
    let a = object_storyboard(&border, 0.5);
    let b = object_storyboard(&border, 0.3);

    Storyboard::begin(&a).expect("begin a");
    scene.frame(0);
    assert!((opacity(&border) - 0.5).abs() < 0.001);
    Storyboard::begin(&b).expect("begin b");
    scene.frame(1);
    assert!((opacity(&border) - 0.3).abs() < 0.001);
    Storyboard::stop(&a).expect("stop a");
    assert!(
        (opacity(&border) - 0.3).abs() < 0.001,
        "A no longer owns Opacity and must not clear it"
    );
    Storyboard::stop(&b).expect("stop b");
    scene.frame(2);
    assert!((opacity(&border) - 1.0).abs() < 0.001);
}

#[test]
fn when_zero_duration_ends_with_final_state() {
    let scene = Scene::new();
    let border = border_with_opacity(&scene, 1.0);

    for (fill_behavior, expected) in [(0i64, 0.2), (1i64, 1.0)] {
        let storyboard = linear_storyboard(&border, &[(0, 0.4), (1_000, 0.2)]);
        let animation = Storyboard::children(&storyboard)[0].clone();
        animation
            .set_value(
                PropertyIndex(PROP_TIMELINE_DURATION),
                Value::Struct(StructValue::Duration(Duration::TimeSpan(0))),
            )
            .expect("duration");
        support::set_enum(&animation, PROP_TIMELINE_FILLBEHAVIOR, fill_behavior);
        Storyboard::begin(&storyboard).expect("begin");
        scene.frame(0);
        assert!(
            (opacity(&border) - expected).abs() < 0.001,
            "FillBehavior {fill_behavior}: expected {expected}, got {}",
            opacity(&border)
        );
        Storyboard::stop(&storyboard).expect("stop");
        scene.frame(1);
    }
}

#[test]
fn when_not_theme_generated_begin_is_dispatched() {
    let scene = Scene::new();
    let border = border_with_opacity(&scene, 1.0);
    let storyboard = linear_storyboard(&border, &[(0, 0.9)]);
    let frame = key_frames(&single_double(&storyboard)).remove(0);
    Storyboard::begin(&storyboard).expect("begin");

    // Mimics a TemplatedParent binding on DoubleKeyFrame.Value that resolves right after Begin.
    let binding = uno_binding::Binding::create();
    uno_binding::Binding::set_source(&binding, Value::F64(0.35)).expect("Source");
    uno_binding::set_binding(&frame, PropertyIndex(PROP_DOUBLEKEYFRAME_VALUE), &binding);

    scene.frame(0);
    assert!((opacity(&border) - 0.35).abs() < 0.001, "Opacity is {}", opacity(&border));
    Storyboard::stop(&storyboard).expect("stop");
}

#[test]
fn when_superseded_while_running_old_stops_writing() {
    let scene = Scene::new();
    let border = border_with_opacity(&scene, 1.0);
    let a = linear_storyboard(&border, &[(2_000, 0.2)]);
    Storyboard::begin(&a).expect("begin a");
    scene.frame(0);
    scene.frame(200);

    let b = object_storyboard(&border, 0.5);
    Storyboard::begin(&b).expect("begin b");
    scene.frame(201);
    assert!((opacity(&border) - 0.5).abs() < 0.001);
    scene.frame(601);
    assert!(
        (opacity(&border) - 0.5).abs() < 0.001,
        "A still ticks but no longer owns Opacity"
    );
    Storyboard::stop(&a).expect("stop a");
    Storyboard::stop(&b).expect("stop b");
    scene.frame(602);
    assert!((opacity(&border) - 1.0).abs() < 0.001);
}

// ---- Transition types (ANIM-03, D-07) ------------------------------------------------------

fn solid_brush(color: Color) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    brush
        .set_value(
            PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(color)),
        )
        .expect("brush color");
    brush
}

fn background_of(element: &DependencyObject, property: u32) -> Strong<DependencyObject> {
    match element.get_value(PropertyIndex(property)) {
        Value::Object(brush) => brush,
        _ => panic!("element has no background brush"),
    }
}

/// The background colour an element renders: the running transition's colour, else its brush.
fn rendered_background(element: &DependencyObject) -> Color {
    simple_transitions::effective_background_color(element)
        .expect("a background transition is running")
}

fn set_brush_transition(
    element: &DependencyObject,
    transition_property: u32,
    duration_ticks: i64,
) {
    let transition = BrushTransition::create();
    BrushTransition::set_duration_ticks(&transition, duration_ticks).expect("duration");
    element
        .set_value(
            PropertyIndex(transition_property),
            Value::Object(transition),
        )
        .expect("background transition");
}

/// `Given_BackgroundTransition.When_Has_Brush_Transition` (DataRow Grid, StackPanel, Border,
/// ContentPresenter): a background colour change animates over the transition Duration
/// instead of snapping.
#[test]
fn when_has_brush_transition() {
    let scene = Scene::new();
    let red = Color {
        a: 255,
        r: 255,
        g: 0,
        b: 0,
    };
    let blue = Color {
        a: 255,
        r: 0,
        g: 0,
        b: 255,
    };
    let cases: [(&str, Strong<DependencyObject>, u32, u32); 4] = [
        (
            "Grid",
            Grid::create(),
            PROP_PANEL_BACKGROUND,
            PROP_PANEL_BACKGROUNDTRANSITION,
        ),
        (
            "StackPanel",
            StackPanel::create(),
            PROP_PANEL_BACKGROUND,
            PROP_PANEL_BACKGROUNDTRANSITION,
        ),
        (
            "Border",
            Border::create(),
            PROP_BORDER_BACKGROUND,
            PROP_BORDER_BACKGROUNDTRANSITION,
        ),
        (
            "ContentPresenter",
            ContentPresenter::create(),
            PROP_CONTENTPRESENTER_BACKGROUND,
            PROP_CONTENTPRESENTER_BACKGROUNDTRANSITION,
        ),
    ];
    for (index, (name, control, background_property, transition_property)) in
        cases.into_iter().enumerate()
    {
        support::set_f64(&control, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
        support::set_f64(&control, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
        let red_brush = solid_brush(red);
        control
            .set_value(
                PropertyIndex(background_property),
                Value::Object(red_brush),
            )
            .expect("red background");
        set_brush_transition(&control, transition_property, 2_000 * 10_000);
        scene.host(&control);
        let base = index as u64 * 10_000;
        scene.frame(base);

        let blue_brush = solid_brush(blue);
        control
            .set_value(
                PropertyIndex(background_property),
                Value::Object(blue_brush.clone()),
            )
            .expect("blue background");

        scene.frame(base);
        let start = rendered_background(&control);
        assert_eq!((start.r, start.g, start.b), (255, 0, 0), "{name} starts at red");
        assert_eq!(
            SolidColorBrush::color(&blue_brush).expect("color"),
            blue,
            "{name}: the transition never animates the brush itself"
        );

        scene.frame(base + 950);
        let mid = rendered_background(&control);
        assert!(
            (i32::from(mid.r) - 134).abs() <= 3 && (i32::from(mid.b) - 121).abs() <= 3,
            "{name}: expected mid purple around (134, 0, 121), got ({}, {}, {})",
            mid.r,
            mid.g,
            mid.b
        );

        scene.frame(base + 2_000);
        assert_eq!(
            simple_transitions::effective_background_color(&control),
            None,
            "{name}: the completed transition hands back to the brush"
        );
        let end = SolidColorBrush::color(&blue_brush).expect("color");
        assert_eq!(
            (end.r, end.g, end.b, end.a),
            (0, 0, 255, 255),
            "{name} settles on blue"
        );
    }
}

/// `Given_BackgroundTransition.When_Animation_With_Brush_Transition`: a storyboard write to
/// `Background` applies immediately (skipping the transition); leaving the animation
/// reactivates the transition and it animates back gradually.
#[test]
fn when_animation_with_brush_transition() {
    let scene = Scene::new();
    let red = Color {
        a: 255,
        r: 255,
        g: 0,
        b: 0,
    };
    let blue = Color {
        a: 255,
        r: 0,
        g: 0,
        b: 255,
    };
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    let blue_brush = solid_brush(blue);
    border
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(blue_brush.clone()),
        )
        .expect("blue background");
    set_brush_transition(&border, PROP_BORDER_BACKGROUNDTRANSITION, 8_000 * 10_000);
    scene.host(&border);
    scene.frame(0);

    // A storyboard animation sets Background to red (the XAML row's
    // ObjectAnimationUsingKeyFrames in the PointerOver visual state).
    let red_brush = solid_brush(red);
    let animation = ObjectAnimationUsingKeyFrames::create();
    let collection = ObjectAnimationUsingKeyFrames::key_frames(&animation).expect("collection");
    let frame = uno_anim::DiscreteObjectKeyFrame::create();
    frame
        .set_value(
            PropertyIndex(PROP_OBJECTKEYFRAME_KEYTIME),
            Value::Struct(StructValue::KeyTime(uno_types::KeyTime {
                time_span_ticks: 0,
            })),
        )
        .expect("key time");
    frame
        .set_value(
            PropertyIndex(PROP_OBJECTKEYFRAME_VALUE),
            Value::Object(red_brush.clone()),
        )
        .expect("value");
    uno_anim::key_frame_collection::add(&collection, &frame).expect("add frame");
    Storyboard::set_target(&animation, &border).expect("target");
    Storyboard::set_target_property_index(&animation, PropertyIndex(PROP_BORDER_BACKGROUND));
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("child");

    Storyboard::begin(&storyboard).expect("begin");
    scene.frame(1_000);
    let active = background_of(&border, PROP_BORDER_BACKGROUND);
    assert!(active.ptr_eq(&red_brush));
    assert_eq!(
        SolidColorBrush::color(&active).expect("color"),
        red,
        "the animation write is red instantly (the 8s transition is skipped)"
    );

    // Leaving the animation restores the local blue brush and reactivates the transition,
    // which animates the blue brush back from red.
    Storyboard::stop(&storyboard).expect("stop");
    let restored = background_of(&border, PROP_BORDER_BACKGROUND);
    assert!(restored.ptr_eq(&blue_brush));
    scene.frame(2_000);
    let in_flight_start = rendered_background(&border);
    assert_eq!(in_flight_start.r, 255, "transition starts from red");
    scene.frame(3_000);
    let in_flight = rendered_background(&border);
    assert!(
        in_flight.b > 0 && in_flight.b < 200 && in_flight.r > 50 && in_flight.r < 255,
        "expected an in-flight red->blue colour, got ({}, {}, {})",
        in_flight.r,
        in_flight.g,
        in_flight.b
    );
    scene.frame(10_000);
    assert_eq!(
        SolidColorBrush::color(&blue_brush).expect("color"),
        blue,
        "the transition settles on blue"
    );
}

#[test]
fn when_scalar_transition_animates_opacity() {
    let scene = Scene::new();
    let border = border();
    scene.host(&border);
    scene.frame(0);
    support::set_f64(&border, PROP_UIELEMENT_OPACITY, 0.0);
    let transition = ScalarTransition::create();
    ScalarTransition::set_duration_ticks(&transition, 1_000 * 10_000).expect("duration");
    border
        .set_value(
            PropertyIndex(PROP_UIELEMENT_OPACITYTRANSITION),
            Value::Object(transition),
        )
        .expect("opacity transition");
    support::set_f64(&border, PROP_UIELEMENT_OPACITY, 1.0);

    scene.frame(100);
    assert_eq!(opacity(&border), 0.0);
    scene.frame(600);
    let mid = opacity(&border);
    assert!((mid - 0.5).abs() < 0.05, "expected ~0.5 at half duration, got {mid}");
    scene.frame(1_100);
    assert!((opacity(&border) - 1.0).abs() < 0.001);
}

#[test]
fn when_vector3_transition_samples_components() {
    let transition = Vector3Transition::create();
    Vector3Transition::set_duration_ticks(&transition, 1_000 * 10_000).expect("duration");
    Vector3Transition::set_components(
        &transition,
        VECTOR3_COMPONENT_X | VECTOR3_COMPONENT_Y,
    )
    .expect("components");
    assert_eq!(Vector3Transition::components(&transition), 3);

    let at_half = Vector3Transition::sample(
        &transition,
        500_000_000,
        [0.0, 0.0, 0.0],
        [10.0, 20.0, 30.0],
    );
    assert!((at_half[0] - 5.0).abs() < 1e-4);
    assert!((at_half[1] - 10.0).abs() < 1e-4);
    assert_eq!(at_half[2], 30.0, "an unselected component snaps to its target");

    let at_end = Vector3Transition::sample(
        &transition,
        1_000_000_000,
        [0.0, 0.0, 0.0],
        [10.0, 20.0, 30.0],
    );
    assert_eq!(at_end, [10.0, 20.0, 30.0]);
}

#[test]
fn when_popup_theme_transition_stores_offsets_and_generates_storyboard() {
    let scene = Scene::new();
    let transition = PopupThemeTransition::create();
    assert_eq!(PopupThemeTransition::from_vertical_offset(&transition), 40.0);
    support::set_f64(
        &transition,
        PROP_POPUPTHEMETRANSITION_FROMHORIZONTALOFFSET,
        10.0,
    );
    assert_eq!(PopupThemeTransition::from_horizontal_offset(&transition), 10.0);

    let border = border();
    let storyboard = PopupThemeTransition::create_storyboard(&transition, &border, TRIGGER_LOAD);
    assert_eq!(Storyboard::children(&storyboard).len(), 3);
    let transform = layer_transform(&border);
    Storyboard::begin(&storyboard).expect("begin");
    scene.frame(0);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX),
        10.0
    );
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        40.0
    );
    assert_eq!(layer_opacity(&border), 0.0);
    scene.frame(167);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX),
        0.0
    );
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        0.0
    );
    assert!((layer_opacity(&border) - 1.0).abs() < 0.001);
}

#[test]
fn when_edge_ui_theme_transition_slides_from_edge() {
    let scene = Scene::new();
    let transition = EdgeUIThemeTransition::create();
    assert_eq!(EdgeUIThemeTransition::edge(&transition), 1, "default Edge is Top");
    let border = border();
    scene.host(&border);
    scene.frame(0); // layout so the element has a 50x50 render size

    let load = uno_element::simple_transitions::edge_ui_theme_transition_storyboard(
        &transition,
        &border,
        TRIGGER_LOAD,
    );
    let transform = layer_transform(&border);
    Storyboard::begin(&load).expect("begin load");
    scene.frame(0);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        -50.0
    );
    scene.frame(200);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        0.0
    );

    let unload = uno_element::simple_transitions::edge_ui_theme_transition_storyboard(
        &transition,
        &border,
        TRIGGER_UNLOAD,
    );
    Storyboard::begin(&unload).expect("begin unload");
    scene.frame(300);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        0.0
    );
    scene.frame(500);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        -50.0
    );
}

#[test]
fn when_pane_theme_transition_slides_from_edge() {
    let scene = Scene::new();
    let transition = PaneThemeTransition::create();
    assert_eq!(PaneThemeTransition::edge(&transition), 2, "default Edge is Right");
    let border = border();
    scene.host(&border);
    scene.frame(0);

    let load = uno_element::simple_transitions::pane_theme_transition_storyboard(
        &transition,
        &border,
        TRIGGER_LOAD,
    );
    let transform = layer_transform(&border);
    Storyboard::begin(&load).expect("begin load");
    scene.frame(0);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX),
        50.0
    );
    scene.frame(200);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX),
        0.0
    );
}

#[test]
fn when_content_theme_transition_slides_and_fades() {
    let scene = Scene::new();
    let transition = ContentThemeTransition::create();
    assert_eq!(ContentThemeTransition::horizontal_offset(&transition), 0.0);
    assert_eq!(ContentThemeTransition::vertical_offset(&transition), 28.0);

    let incoming_border = border();
    let incoming =
        ContentThemeTransition::storyboards(&transition, &incoming_border, TRIGGER_LOAD);
    assert_eq!(incoming.len(), 1);
    let transform = layer_transform(&incoming_border);
    Storyboard::begin(&incoming[0]).expect("begin incoming");
    scene.frame(0);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        28.0
    );
    assert_eq!(layer_opacity(&incoming_border), 0.0);
    scene.frame(200);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        0.0
    );
    assert!((layer_opacity(&incoming_border) - 1.0).abs() < 0.001);

    let outgoing_border = border();
    let outgoing =
        ContentThemeTransition::storyboards(&transition, &outgoing_border, TRIGGER_UNLOAD);
    assert_eq!(outgoing.len(), 1);
    Storyboard::begin(&outgoing[0]).expect("begin outgoing");
    scene.frame(300);
    assert!((layer_opacity(&outgoing_border) - 1.0).abs() < 0.001);
    scene.frame(467);
    assert!(layer_opacity(&outgoing_border).abs() < 0.001);

    assert_eq!(
        ContentThemeTransition::storyboards(&transition, &incoming_border, TRIGGER_LAYOUT).len(),
        2
    );
}

#[test]
fn when_transition_collection_adds_and_removes() {
    let collection = TransitionCollection::create();
    let content = ContentThemeTransition::create();
    let edge = EdgeUIThemeTransition::create();
    TransitionCollection::add(&collection, &content).expect("add content");
    TransitionCollection::add(&collection, &edge).expect("add edge");
    assert_eq!(TransitionCollection::len(&collection), 2);
    assert!(TransitionCollection::get(&collection, 0).expect("first").ptr_eq(&content));
    assert_eq!(TransitionCollection::items(&collection).len(), 2);
    TransitionCollection::remove(&collection, &content).expect("remove");
    assert_eq!(TransitionCollection::len(&collection), 1);
    assert!(TransitionCollection::get(&collection, 0).expect("first").ptr_eq(&edge));

    let border = Border::create();
    assert_eq!(
        TransitionCollection::add(&collection, &border),
        Err(StoryboardError::InvalidArgument)
    );
    TransitionCollection::clear(&collection);
    assert_eq!(TransitionCollection::len(&collection), 0);
    let _ = Transition::create();
}

#[test]
fn when_navigation_transition_info_stores_state() {
    let info = NavigationTransitionInfo::create();
    assert_eq!(NavigationTransitionInfo::navigation_state(&info), "");
    NavigationTransitionInfo::set_navigation_state(&info, "state");
    assert_eq!(NavigationTransitionInfo::navigation_state(&info), "state");
}

#[test]
fn all_theme_animation_and_transition_types_activate_by_name() {
    let names = [
        "Microsoft.UI.Xaml.Media.Animation.FadeInThemeAnimation",
        "Microsoft.UI.Xaml.Media.Animation.FadeOutThemeAnimation",
        "Microsoft.UI.Xaml.Media.Animation.PopInThemeAnimation",
        "Microsoft.UI.Xaml.Media.Animation.PopOutThemeAnimation",
        "Microsoft.UI.Xaml.Media.Animation.PointerUpThemeAnimation",
        "Microsoft.UI.Xaml.Media.Animation.PointerDownThemeAnimation",
        "Microsoft.UI.Xaml.Media.Animation.RepositionThemeAnimation",
        "Microsoft.UI.Xaml.Media.Animation.DragItemThemeAnimation",
        "Microsoft.UI.Xaml.Media.Animation.DragOverThemeAnimation",
        "Microsoft.UI.Xaml.Media.Animation.DrillInThemeAnimation",
        "Microsoft.UI.Xaml.Media.Animation.DrillOutThemeAnimation",
        "Microsoft.UI.Xaml.Media.Animation.DropTargetItemThemeAnimation",
        "Microsoft.UI.Xaml.Media.Animation.SplitOpenThemeAnimation",
        "Microsoft.UI.Xaml.Media.Animation.SplitCloseThemeAnimation",
        "Microsoft.UI.Xaml.Media.Animation.SwipeBackThemeAnimation",
        "Microsoft.UI.Xaml.Media.Animation.SwipeHintThemeAnimation",
        "Microsoft.UI.Xaml.Media.Animation.Transition",
        "Microsoft.UI.Xaml.Media.Animation.TransitionCollection",
        "Microsoft.UI.Xaml.Media.Animation.ContentThemeTransition",
        "Microsoft.UI.Xaml.Media.Animation.EdgeUIThemeTransition",
        "Microsoft.UI.Xaml.Media.Animation.PopupThemeTransition",
        "Microsoft.UI.Xaml.Media.Animation.PaneThemeTransition",
        "Microsoft.UI.Xaml.BrushTransition",
        "Microsoft.UI.Xaml.ScalarTransition",
        "Microsoft.UI.Xaml.Vector3Transition",
    ];
    for name in names {
        let object = activate(name).unwrap_or_else(|error| panic!("activate {name}: {error}"));
        assert!(object.type_index().0 != 0, "{name} has a type index");
    }
}

// ---- Given_TransitionTarget: the theme layer ------------------------------------------------
//
// Upstream sets a `TransitionTarget` object with fixed values on the element. The layer of this
// port has no public object, so these tests set the values on its hidden properties, or animate
// them, and look at the visual and at the drawn picture.

/// `CreateSetup`: a red 100 x 100 Border at the left top of a white page of 200 x 200.
fn layer_setup() -> (Scene, Strong<DependencyObject>) {
    let scene = Scene::new();
    let page = Grid::create();
    set_object(&page, PROP_PANEL_BACKGROUND, &solid_brush(WHITE));
    let sut = Border::create();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    support::set_enum(&sut, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&sut, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    set_object(&sut, PROP_BORDER_BACKGROUND, &solid_brush(RED));
    support::append_child(&page, &sut);
    scene.host(&page);
    scene.frame(0);
    (scene, sut)
}

const WHITE: Color = Color { a: 255, r: 255, g: 255, b: 255 };
const RED: Color = Color { a: 255, r: 255, g: 0, b: 0 };

/// Draws the frame at `now_ms` and gives the colour at each of `points`.
fn pixels(scene: &Scene, now_ms: u64, points: &[(u32, u32)]) -> Vec<Color> {
    let snapshot =
        composition_target::frame(&scene.root.content_root(), &scene.factory, now_ms * 1_000_000)
            .expect("frame");
    let (width, height) = snapshot.size_px;
    let mut target = scene.factory.create_software_target(width, height).expect("target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let rgba = target.read_pixels();
    points
        .iter()
        .map(|(x, y)| {
            let at = ((y * width + x) * 4) as usize;
            Color { r: rgba[at], g: rgba[at + 1], b: rgba[at + 2], a: rgba[at + 3] }
        })
        .collect()
}

fn visual_opacity(element: &DependencyObject) -> f64 {
    f64::from(UIElement::visual(element).opacity())
}

/// Where the visual of `element` has the point `(x, y)` of the element, apart from its layout
/// offset.
fn visual_point(element: &DependencyObject, x: f32, y: f32) -> (f32, f32) {
    let m = UIElement::visual(element).transform_matrix();
    (x * m[0] + y * m[4] + m[12], x * m[1] + y * m[5] + m[13])
}

fn assert_near(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 0.001, "expected {expected}, got {actual}");
}

/// One `DoubleAnimation` to `to`, with the opt-in for dependent animations that the generators set.
fn double_animation(to: f64, duration_ms: i64) -> Strong<DependencyObject> {
    let animation = DoubleAnimation::create();
    for (property, value) in [
        (PROP_DOUBLEANIMATION_TO, Value::F64(to)),
        (PROP_DOUBLEANIMATION_ENABLEDEPENDENTANIMATION, Value::Bool(true)),
        (
            PROP_TIMELINE_DURATION,
            Value::Struct(StructValue::Duration(Duration::TimeSpan(duration_ms * 10_000))),
        ),
    ] {
        animation.set_value(PropertyIndex(property), value).expect("animation property");
    }
    animation
}

fn animate_to(
    target: &Strong<DependencyObject>,
    property: PropertyIndex,
    to: f64,
    duration_ms: i64,
) -> Strong<DependencyObject> {
    let animation = double_animation(to, duration_ms);
    Storyboard::set_target(&animation, target).expect("target");
    Storyboard::set_target_property_index(&animation, property);
    let storyboard = Storyboard::create();
    Storyboard::add_child(&storyboard, &animation).expect("child");
    storyboard
}

fn layer_opacity_property(element: &DependencyObject) -> PropertyIndex {
    theme_layer::opacity_property(element).expect("a number for the hidden opacity")
}

fn set_layer_opacity(element: &DependencyObject, value: f64) {
    element.set_value(layer_opacity_property(element), Value::F64(value)).expect("layer opacity");
}

fn set_layer_origin(element: &DependencyObject, x: f64, y: f64) {
    let property = theme_layer::transform_origin_property(element).expect("a number");
    element
        .set_value(property, Value::Struct(StructValue::Point(Point { x, y })))
        .expect("layer origin");
}

fn set_translate(element: &DependencyObject, x: f64) -> Strong<DependencyObject> {
    let transform = CompositeTransform::create();
    support::set_f64(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX, x);
    set_object(element, PROP_UIELEMENT_RENDERTRANSFORM, &transform);
    transform
}

#[test]
fn when_opacity_multiplies_element_opacity() {
    let (scene, sut) = layer_setup();
    support::set_f64(&sut, PROP_UIELEMENT_OPACITY, 0.8);
    let storyboard = animate_to(&sut, layer_opacity_property(&sut), 0.0, 200);
    Storyboard::begin(&storyboard).expect("begin");
    scene.frame(0);
    assert_near(visual_opacity(&sut), 0.8);

    // Red at 0.4 over white.
    let red = pixels(&scene, 100, &[(50, 50)])[0];
    assert_near(visual_opacity(&sut), 0.4);
    assert!(red.r == 255 && red.g.abs_diff(153) <= 1 && red.b.abs_diff(153) <= 1, "{red:?}");
    assert_eq!(opacity(&sut), 0.8, "Opacity is what the app has set");
    assert!(!sut.is_animated(PropertyIndex(PROP_UIELEMENT_OPACITY)));

    Storyboard::stop(&storyboard).expect("stop");
    scene.frame(110);
    assert_near(visual_opacity(&sut), 0.8);
}

#[test]
fn when_opacity_out_of_range_is_clamped() {
    let (scene, sut) = layer_setup();
    support::set_f64(&sut, PROP_UIELEMENT_OPACITY, 0.5);
    for (time, value, expected) in [
        (16, 0.5, 0.25),
        (32, 3.0, 0.5),
        (48, -1.0, 0.0),
        (64, f64::INFINITY, 0.5),
        (80, f64::NEG_INFINITY, 0.0),
        (96, f64::NAN, 0.5),
    ] {
        set_layer_opacity(&sut, value);
        scene.frame(time);
        assert_near(visual_opacity(&sut), expected);
    }
}

/// `When_TranslateX_Moves_Pixels_But_Not_Layout`.
#[test]
fn when_translate_x_moves_pixels_but_not_layout() {
    let (scene, sut) = layer_setup();
    let offset_before = UIElement::layout_offset(&sut);
    let slot_before = UIElement::layout_slot(&sut);

    support::set_f64(&theme_layer::transform(&sut), PROP_COMPOSITETRANSFORM_TRANSLATEX, 50.0);
    let colors = pixels(&scene, 16, &[(25, 50), (125, 50), (175, 50)]);

    assert_eq!(UIElement::layout_offset(&sut), offset_before);
    assert_eq!(UIElement::layout_slot(&sut), slot_before);
    assert_eq!(colors, [WHITE, RED, WHITE]);
}

#[test]
fn when_translate_x_animated_by_reference() {
    let (scene, sut) = layer_setup();
    let of_the_app = set_translate(&sut, 0.0);
    let transform = theme_layer::transform(&sut);
    let storyboard =
        animate_to(&transform, PropertyIndex(PROP_COMPOSITETRANSFORM_TRANSLATEX), 50.0, 200);
    Storyboard::begin(&storyboard).expect("begin");
    scene.frame(0);
    assert_eq!(visual_point(&sut, 0.0, 0.0), (0.0, 0.0));
    scene.frame(100);
    assert_eq!(visual_point(&sut, 0.0, 0.0), (25.0, 0.0));
    assert!(render_transform(&sut).ptr_eq(&of_the_app));
    assert_eq!(f64_property(&of_the_app, PROP_COMPOSITETRANSFORM_TRANSLATEX), 0.0);

    assert_eq!(pixels(&scene, 200, &[(25, 50), (125, 50)]), [WHITE, RED]);

    Storyboard::stop(&storyboard).expect("stop");
    scene.frame(210);
    assert_eq!(visual_point(&sut, 0.0, 0.0), (0.0, 0.0));
}

#[test]
fn when_scale_x_about_transform_origin() {
    let (scene, sut) = layer_setup();
    support::set_f64(&theme_layer::transform(&sut), PROP_COMPOSITETRANSFORM_SCALEX, 0.5);
    scene.frame(16);
    assert_eq!(visual_point(&sut, 100.0, 50.0), (50.0, 50.0));

    // The origin alone moves the element too.
    set_layer_origin(&sut, 1.0, 0.5);
    let colors = pixels(&scene, 32, &[(25, 50), (75, 50)]);
    assert_eq!(visual_point(&sut, 100.0, 50.0), (100.0, 50.0), "the right edge stays");
    assert_eq!(colors, [WHITE, RED]);
}

#[test]
fn when_transform_composes_after_render_transform() {
    let (scene, sut) = layer_setup();
    let of_the_app = set_translate(&sut, 20.0);
    let transform = theme_layer::transform(&sut);
    support::set_f64(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX, 30.0);
    assert_eq!(
        pixels(&scene, 16, &[(45, 50), (55, 50), (145, 50), (155, 50)]),
        [WHITE, RED, RED, WHITE]
    );

    // With a rotation the order shows: first the 20 of the app, then a quarter turn, then 30.
    support::set_f64(&transform, PROP_COMPOSITETRANSFORM_ROTATION, 90.0);
    scene.frame(32);
    assert_eq!(visual_point(&sut, 0.0, 0.0), (30.0, 20.0));
    assert!(render_transform(&sut).ptr_eq(&of_the_app));
}

#[test]
fn when_right_to_left_transform_applies_before_flip() {
    let (scene, sut) = layer_setup();
    support::set_enum(&sut, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, 1);
    support::set_f64(&theme_layer::transform(&sut), PROP_COMPOSITETRANSFORM_TRANSLATEX, 20.0);
    // The flip turns the movement round: visually to the left.
    assert_eq!(
        pixels(&scene, 16, &[(10, 50), (70, 50), (90, 50)]),
        [RED, RED, WHITE]
    );
}

#[test]
fn when_no_transition_target_unaffected() {
    let (scene, sut) = layer_setup();
    support::set_f64(&sut, PROP_UIELEMENT_OPACITY, 0.5);
    scene.frame(16);
    assert_near(visual_opacity(&sut), 0.5);
    assert_eq!(visual_point(&sut, 0.0, 0.0), (0.0, 0.0));
    assert_eq!(
        sut.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM)),
        Value::Null
    );
}

/// A layer is not taken away here: the end of its animations leaves it at rest.
#[test]
fn when_transition_target_removed_restores_element() {
    let (scene, sut) = layer_setup();
    let transform = theme_layer::transform(&sut);
    let storyboards = [
        animate_to(&sut, layer_opacity_property(&sut), 0.5, 0),
        animate_to(&transform, PropertyIndex(PROP_COMPOSITETRANSFORM_TRANSLATEX), 50.0, 0),
    ];
    for storyboard in &storyboards {
        Storyboard::begin(storyboard).expect("begin");
    }
    scene.frame(16);
    assert_near(visual_opacity(&sut), 0.5);
    assert_eq!(visual_point(&sut, 0.0, 0.0), (50.0, 0.0));

    for storyboard in &storyboards {
        Storyboard::stop(storyboard).expect("stop");
    }
    assert_eq!(pixels(&scene, 32, &[(75, 50), (125, 50)]), [RED, WHITE]);
    assert_near(visual_opacity(&sut), 1.0);
}

/// What a click at `(x, y)` of the page hits.
fn hit(scene: &Scene, x: f64, y: f64) -> Strong<DependencyObject> {
    uno_element::top_most_element_at(&scene.root.content_root(), Point { x, y }).expect("a hit")
}

const BLUE: Color = Color { a: 255, r: 0, g: 0, b: 255 };

#[test]
fn when_clip_transform_clips_sticky_and_hit_test() {
    let (scene, border) = layer_setup();
    let page = border.parent().expect("the page");
    // A canvas does not clip, so its child outside its bounds shows whether the clip is there.
    let overflow = Border::create();
    support::set_f64(&overflow, PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&overflow, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    support::set_f64(&overflow, PROP_CANVAS_LEFT, 120.0);
    support::set_f64(&overflow, PROP_CANVAS_TOP, 25.0);
    set_object(&overflow, PROP_BORDER_BACKGROUND, &solid_brush(BLUE));
    let sut = Canvas::create();
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
    support::set_enum(&sut, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&sut, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    set_object(&sut, PROP_PANEL_BACKGROUND, &solid_brush(RED));
    support::append_child(&sut, &overflow);
    support::append_child(&page, &sut);

    // A layer alone does not clip.
    theme_layer::transform(&sut);
    set_layer_opacity(&sut, 1.0);
    assert_eq!(pixels(&scene, 16, &[(145, 50)]), [BLUE]);
    assert!(hit(&scene, 145.0, 50.0).ptr_eq(&overflow));

    support::set_visibility(&border, false);
    let clip = theme_layer::clip_transform(&sut);
    support::set_f64(&clip, PROP_COMPOSITETRANSFORM_TRANSLATEX, -50.0);
    assert_eq!(pixels(&scene, 32, &[(25, 50), (75, 50), (145, 50)]), [RED, WHITE, WHITE]);
    assert!(hit(&scene, 25.0, 50.0).ptr_eq(&sut));
    assert!(hit(&scene, 75.0, 50.0).ptr_eq(&page));
    assert!(hit(&scene, 145.0, 50.0).ptr_eq(&page));

    // At rest the clip stays, at the bounds of the element.
    support::set_f64(&clip, PROP_COMPOSITETRANSFORM_TRANSLATEX, 0.0);
    assert_eq!(pixels(&scene, 48, &[(25, 50), (75, 50), (145, 50)]), [RED, RED, WHITE]);
    assert!(hit(&scene, 75.0, 50.0).ptr_eq(&sut));
    assert!(hit(&scene, 145.0, 50.0).ptr_eq(&page));

    // So it does for a value that f32 cannot hold.
    clip.set_animated_value(PropertyIndex(PROP_COMPOSITETRANSFORM_TRANSLATEX), Value::F64(1e300))
        .expect("a finite f64");
    assert_eq!(pixels(&scene, 64, &[(25, 50), (75, 50), (145, 50)]), [RED, RED, WHITE]);
}

#[test]
fn when_clip_transform_about_clip_transform_origin() {
    let (scene, sut) = layer_setup();
    let clip = theme_layer::clip_transform(&sut);
    support::set_f64(&clip, PROP_COMPOSITETRANSFORM_SCALEX, 0.5);
    assert_eq!(pixels(&scene, 16, &[(25, 50), (75, 50)]), [RED, WHITE]);
    // The origin alone moves the clip too.
    theme_layer::set_clip_origin(&sut, (1.0, 0.0));
    assert_eq!(pixels(&scene, 32, &[(25, 50), (75, 50)]), [WHITE, RED]);
}

#[test]
fn when_clip_transform_intersects_explicit_clip() {
    let (scene, sut) = layer_setup();
    let explicit = RectangleGeometry::create();
    explicit
        .set_value(
            PropertyIndex(PROP_RECTANGLEGEOMETRY_RECT),
            Value::Struct(StructValue::Rect(uno_types::Rect {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 40.0,
            })),
        )
        .expect("Rect");
    set_object(&sut, PROP_UIELEMENT_CLIP, &explicit);
    let clip = theme_layer::clip_transform(&sut);
    support::set_f64(&clip, PROP_COMPOSITETRANSFORM_TRANSLATEX, -50.0);
    assert_eq!(
        pixels(&scene, 16, &[(25, 20), (75, 20), (25, 70)]),
        [RED, WHITE, WHITE]
    );
}

/// An element that is larger than its slot has a clip of the layout too: in its own space, and for
/// a panel in the space of its parent. Drawing and hit test see what both leave (T-14-11).
#[test]
fn the_clip_of_the_layer_is_cut_with_the_clip_of_the_layout() {
    for is_panel in [false, true] {
        let (scene, first) = layer_setup();
        let page = first.parent().expect("the page");
        support::set_visibility(&first, false);
        // 100 px high in a slot of 60, moved 10 px to the right by the app.
        let (sut, background) = if is_panel {
            (Grid::create(), PROP_PANEL_BACKGROUND)
        } else {
            (Border::create(), PROP_BORDER_BACKGROUND)
        };
        support::set_f64(&sut, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
        support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 100.0);
        support::set_enum(&sut, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
        support::set_enum(&sut, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
        set_object(&sut, background, &solid_brush(RED));
        set_translate(&sut, 10.0);
        let slot = Border::create();
        support::set_f64(&slot, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
        support::set_f64(&slot, PROP_FRAMEWORKELEMENT_HEIGHT, 60.0);
        support::set_enum(&slot, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
        set_object(&slot, PROP_BORDER_CHILD, &sut);
        support::append_child(&page, &slot);

        // Only the clip of the layout, and a layer without a clip leaves it alone.
        assert_eq!(pixels(&scene, 16, &[(50, 50), (50, 70)]), [RED, WHITE], "panel: {is_panel}");
        let before = UIElement::visual(&sut).layout_clip().expect("a clip of the layout");
        assert_eq!(before.is_ancestor_clip, is_panel);
        set_layer_opacity(&sut, 1.0);
        theme_layer::transform(&sut);
        scene.frame(32);
        assert_eq!(UIElement::visual(&sut).layout_clip(), Some(before));

        // The lower half of the element: 50 to 100, of which the layout leaves 50 to 60.
        let clip = theme_layer::clip_transform(&sut);
        support::set_f64(&clip, PROP_COMPOSITETRANSFORM_TRANSLATEY, 50.0);
        let points = [(50, 25), (50, 55), (50, 70), (105, 55), (115, 55)];
        assert_eq!(
            pixels(&scene, 48, &points),
            [WHITE, RED, WHITE, RED, WHITE],
            "panel: {is_panel}"
        );
        for ((x, y), is_red) in points.into_iter().zip([false, true, false, true, false]) {
            let hit = hit(&scene, f64::from(x), f64::from(y));
            assert_eq!(hit.ptr_eq(&sut), is_red, "panel: {is_panel}, a click at ({x}, {y})");
        }
    }
}

#[test]
fn split_open_uncovers_the_element_from_its_middle() {
    let (scene, sut) = layer_setup();
    let page = sut.parent().expect("the page");
    support::set_f64(&sut, PROP_FRAMEWORKELEMENT_HEIGHT, 200.0);
    scene.frame(0);
    let animation = SplitOpenThemeAnimation::create();
    set_object(&animation, PROP_SPLITOPENTHEMEANIMATION_OPENEDTARGET, &sut);
    support::set_f64(&animation, PROP_SPLITOPENTHEMEANIMATION_OPENEDLENGTH, 200.0);
    let _storyboard = begin(&animation, &sut);

    // At the start half of the height: 50 to 150.
    let points = [(50, 45), (50, 55), (50, 145), (50, 155)];
    assert_eq!(pixels(&scene, 16, &points), [WHITE, RED, RED, WHITE]);
    for ((x, y), is_red) in points.into_iter().zip([false, true, true, false]) {
        let hit = hit(&scene, f64::from(x), f64::from(y));
        assert!(hit.ptr_eq(if is_red { &sut } else { &page }), "a click at ({x}, {y})");
    }

    // On the way more, about the same middle.
    let clip = |time| {
        scene.frame(time);
        UIElement::visual(&sut).layout_clip().expect("the clip of the layer").rect
    };
    let half_way = clip(24);
    assert!(half_way.height > 100.0 && half_way.height < 200.0, "{half_way:?}");
    assert!((half_way.y + half_way.height / 2.0 - 100.0).abs() < 0.01, "{half_way:?}");

    let all = [(50, 1), (50, 45), (50, 155), (50, 198)];
    assert_eq!(pixels(&scene, 16 + 250, &all), [RED; 4]);
    assert!(hit(&scene, 50.0, 1.0).ptr_eq(&sut));
    assert!(hit(&scene, 50.0, 198.0).ptr_eq(&sut));
}

/// A transform that leaves the range of the numbers draws the element at rest (T-14-08).
#[test]
fn a_matrix_that_is_not_finite_counts_as_no_transform() {
    let (scene, sut) = layer_setup();
    let transform = theme_layer::transform(&sut);
    let x = PropertyIndex(PROP_COMPOSITETRANSFORM_TRANSLATEX);
    // The transform refuses these two itself.
    assert!(transform.set_animated_value(x, Value::F64(f64::NAN)).is_err());
    assert!(transform.set_animated_value(x, Value::F64(f64::INFINITY)).is_err());
    // A number of f64 that f32 cannot hold.
    transform.set_animated_value(x, Value::F64(1e300)).expect("a finite f64");
    assert_eq!(pixels(&scene, 16, &[(50, 50), (150, 50)]), [RED, WHITE]);
    assert_eq!(visual_point(&sut, 0.0, 0.0), (0.0, 0.0));

    transform.set_animated_value(x, Value::F64(10.0)).expect("translate");
    support::set_f64(&transform, PROP_COMPOSITETRANSFORM_SCALEX, 0.5);
    for bad in [f64::NAN, f64::INFINITY] {
        set_layer_origin(&sut, bad, 0.0);
        scene.frame(32);
        assert_eq!(visual_point(&sut, 0.0, 0.0), (0.0, 0.0), "origin {bad}");
    }
    set_layer_origin(&sut, 0.0, 0.0);
    scene.frame(48);
    assert_eq!(visual_point(&sut, 0.0, 0.0), (10.0, 0.0));
}

/// The registry of runtime properties is swapped while XAML is compiled (T-14-10).
#[test]
fn a_layer_works_before_and_after_a_swap_of_the_registry() {
    let (scene, before) = layer_setup();
    let inside = border();
    support::append_child(&before.parent().expect("the page"), &inside);
    // A foreign property at the place that the hidden one gets inside.
    let foreign = uno_props::DependencyProperty::register(
        TypeIndex(TYPE_UIELEMENT),
        "Foreign",
        VALUE_KIND_F64,
        uno_props::PropertyMetadata::default(),
        0,
    )
    .expect("register");
    inside.set_value(foreign, Value::F64(0.25)).expect("foreign value");
    set_layer_opacity(&before, 0.5);

    let number_inside = uno_meta::dynamic_metadata::with_compiler_registry(|| {
        assert_eq!(before.get_value(layer_opacity_property(&before)), Value::F64(1.0));
        layer_opacity_property(&inside)
    });
    assert_eq!(number_inside, foreign, "the test means a number that is taken outside");

    scene.frame(16);
    assert_near(visual_opacity(&before), 0.5);
    assert_near(visual_opacity(&inside), 1.0);
    for element in [&before, &inside] {
        set_layer_opacity(element, 1.0);
        let storyboard = animate_to(element, layer_opacity_property(element), 0.0, 200);
        Storyboard::begin(&storyboard).expect("begin");
        scene.frame(1000);
        scene.frame(1100);
        assert_near(visual_opacity(element), 0.5);
        Storyboard::stop(&storyboard).expect("stop");
        scene.frame(2000);
    }
    assert_eq!(inside.get_value(foreign), Value::F64(0.25));
}

/// No path of a storyboard or a setter reaches the hidden properties (T-14-09).
#[test]
fn a_property_path_does_not_find_the_hidden_properties() {
    let (_scene, sut) = layer_setup();
    // Registered now, so the names are there to be found.
    layer_opacity_property(&sut);
    theme_layer::transform_origin_property(&sut);
    for name in [theme_layer::OPACITY_NAME, theme_layer::TRANSFORM_ORIGIN_NAME] {
        for path in [
            name.to_string(),
            format!("({name})"),
            format!("(UIElement.{name})"),
            format!("(Border.{name})"),
        ] {
            let animation = double_animation(0.0, 200);
            Storyboard::set_target(&animation, &sut).expect("target");
            let storyboard = Storyboard::create();
            Storyboard::add_child(&storyboard, &animation).expect("child");
            let refused = Storyboard::set_target_property(&animation, &path).is_err()
                || Storyboard::begin(&storyboard).is_err();
            assert!(refused, "{path}");
        }
    }
}

// ---- The generators move the layer, not the properties of the app ---------------------------

/// Sets the property `name` of a theme animation when its type has it.
fn set_if_present(animation: &DependencyObject, name: &str, value: Value) {
    if let Some(property) = metadata_api::property_by_name(animation.type_index(), name) {
        animation.set_value(property, value).unwrap_or_else(|error| panic!("{name}: {error:?}"));
    }
}

/// The theme animation `name` with every target and offset that its type has.
fn configured(
    name: &str,
    sut: &Strong<DependencyObject>,
    second: &Strong<DependencyObject>,
    opened: &Strong<DependencyObject>,
    content: &Strong<DependencyObject>,
) -> Strong<DependencyObject> {
    let animation = activate(&format!("Microsoft.UI.Xaml.Media.Animation.{name}ThemeAnimation"))
        .unwrap_or_else(|error| panic!("{name}: {error}"));
    for (property, value) in [
        ("EntranceTarget", Value::Object(sut.clone())),
        ("ExitTarget", Value::Object(second.clone())),
        ("OpenedTarget", Value::Object(opened.clone())),
        ("ContentTarget", Value::Object(content.clone())),
        ("ClosedTarget", Value::Object(second.clone())),
        ("OpenedLength", Value::F64(100.0)),
        ("ContentTranslationOffset", Value::F64(12.0)),
        ("FromHorizontalOffset", Value::F64(12.0)),
        ("ToOffset", Value::F64(12.0)),
        ("ToHorizontalOffset", Value::F64(12.0)),
    ] {
        set_if_present(&animation, property, value);
    }
    animation
}

/// Where the point `(x, y)` of an element of 100 x 100 goes: first the 7 px of the app, then the
/// scale and the way of the hidden transform.
fn expected_point(sut: &Strong<DependencyObject>, x: f64, y: f64) -> (f64, f64) {
    let layer = theme_layer::transform(sut);
    let origin = theme_layer::transform_origin_property(sut).expect("a number");
    let Value::Struct(StructValue::Point(origin)) = sut.get_value(origin) else {
        panic!("the origin is a point");
    };
    let axis = |at: f64, origin: f64, center: u32, scale: u32, translate: u32| {
        let center = origin * 100.0 + f64_property(&layer, center);
        (at - center) * f64_property(&layer, scale) + center + f64_property(&layer, translate)
    };
    (
        axis(
            x + 7.0,
            origin.x,
            PROP_COMPOSITETRANSFORM_CENTERX,
            PROP_COMPOSITETRANSFORM_SCALEX,
            PROP_COMPOSITETRANSFORM_TRANSLATEX,
        ),
        axis(
            y,
            origin.y,
            PROP_COMPOSITETRANSFORM_CENTERY,
            PROP_COMPOSITETRANSFORM_SCALEY,
            PROP_COMPOSITETRANSFORM_TRANSLATEY,
        ),
    )
}

/// Where to look for a value in between of the opacity: on the second element, at which ms.
type Fade = Option<(bool, u64)>;

/// Every theme animation: its type, how long it runs in ms, and its fade.
const THEME_ANIMATIONS: [(&str, u64, Fade); 16] = [
    ("FadeIn", 167, Some((false, 83))),
    ("FadeOut", 167, Some((false, 83))),
    ("PopIn", 167, Some((false, 83))),
    ("PopOut", 167, Some((false, 83))),
    ("PointerDown", 177, None),
    ("PointerUp", 350, None),
    ("Reposition", 200, None),
    ("DragItem", 240, Some((false, 24))),
    ("DragOver", 200, None),
    ("DrillIn", 983, Some((true, 20))),
    ("DrillOut", 533, Some((true, 20))),
    ("DropTargetItem", 240, None),
    ("SplitOpen", 250, Some((true, 41))),
    ("SplitClose", 167, Some((false, 125))),
    ("SwipeBack", 200, None),
    ("SwipeHint", 600, None),
];

#[test]
fn each_theme_animation_leaves_transform_and_opacity_of_the_app_alone() {
    for (name, duration, fade) in THEME_ANIMATIONS {
        let (scene, sut) = layer_setup();
        let second = border();
        support::append_child(&sut.parent().expect("the page"), &second);
        // The part of a split animation that says less about `sut`.
        let third = border();
        support::append_child(&sut.parent().expect("the page"), &third);
        let (opened, content) = if name == "SplitClose" { (&sut, &third) } else { (&third, &sut) };
        // Not a CompositeTransform: one of those could be taken over by accident.
        let of_the_app = TranslateTransform::create();
        support::set_f64(&of_the_app, PROP_TRANSLATETRANSFORM_X, 7.0);
        set_object(&sut, PROP_UIELEMENT_RENDERTRANSFORM, &of_the_app);
        support::set_f64(&sut, PROP_UIELEMENT_OPACITY, 0.8);
        scene.frame(0);

        let animation = configured(name, &sut, &second, opened, content);
        let mut start = 1000;
        let mut pressed = None;
        let down = PointerDownThemeAnimation::create();
        if name == "FadeIn" {
            set_layer_opacity(&sut, 0.0);
        } else if name == "PointerUp" {
            pressed = Some(begin(&down, &sut));
            scene.frame(500);
            scene.frame(700);
            start = 700;
        }

        let storyboard = begin(&animation, &sut);
        assert!(!Storyboard::children(&generated(&animation)).is_empty(), "{name} has timelines");
        let mut moved = false;
        let half = fade.map_or(duration / 2, |(_, half)| half);
        for time in [0, half, duration - 1, duration + 50] {
            scene.frame(start + time);
            let what = format!("{name} at {time} ms");
            assert!(
                matches!(
                    sut.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM)),
                    Value::Object(transform) if transform.ptr_eq(&of_the_app)
                ),
                "{what}: RenderTransform is the object of the app"
            );
            assert_eq!(f64_property(&of_the_app, PROP_TRANSLATETRANSFORM_X), 7.0, "{what}");
            assert_eq!(
                point_property(&sut, PROP_UIELEMENT_RENDERTRANSFORMORIGIN),
                (0.0, 0.0),
                "{what}"
            );
            assert_eq!(opacity(&sut), 0.8, "{what}: Opacity is that of the app");
            let layer = sut.get_value(layer_opacity_property(&sut));
            let Value::F64(layer) = layer else { panic!("{what}: {layer:?}") };
            assert_near(visual_opacity(&sut), 0.8 * layer);
            for (x, y) in [(0.0, 0.0), (100.0, 100.0)] {
                let actual = visual_point(&sut, x as f32, y as f32);
                let expected = expected_point(&sut, x, y);
                assert!(
                    (f64::from(actual.0) - expected.0).abs() < 0.01
                        && (f64::from(actual.1) - expected.1).abs() < 0.01,
                    "{what}: ({x}, {y}) goes to {actual:?}, not {expected:?}"
                );
            }
            moved |= layer != 1.0 || visual_point(&sut, 0.0, 0.0) != (7.0, 0.0);
            // A timeline that does not tick has no value in between.
            if let Some((on_second, half)) = fade
                && half == time
            {
                let element = if on_second { &second } else { &sut };
                let of_the_app = if on_second { 1.0 } else { 0.8 };
                let value = visual_opacity(element) / of_the_app;
                let end = if name == "DragItem" { 0.65 } else if name == "SplitOpen" { 0.5 } else { 0.0 };
                assert!(value > end + 0.01 && value < 0.99, "{what}: opacity {value}");
            }
        }
        assert!(moved, "{name} moves or fades the element");

        for storyboard in [Some(storyboard), pressed].into_iter().flatten() {
            Storyboard::stop(&storyboard).expect("stop");
        }
        if name == "FadeIn" {
            set_layer_opacity(&sut, 1.0);
        }
        scene.frame(start + duration + 100);
        assert_near(visual_opacity(&sut), 0.8);
        assert_eq!(visual_point(&sut, 0.0, 0.0), (7.0, 0.0), "{name} after its end");
        assert!(render_transform(&sut).ptr_eq(&of_the_app), "{name} after its end");
    }
}

#[test]
fn pointer_up_needs_a_tilt_of_the_layer_and_not_a_transform_of_the_app() {
    let (scene, sut) = layer_setup();
    let of_the_app = set_translate(&sut, 7.0);
    support::set_f64(&of_the_app, PROP_COMPOSITETRANSFORM_SCALEX, 0.5);
    let up = PointerUpThemeAnimation::create();
    Storyboard::set_target(&up, &sut).expect("target");
    let timelines = |up| {
        let storyboard = DynamicTimeline::generate(up, false).expect("generate");
        Storyboard::children(&storyboard).len()
    };
    assert_eq!(timelines(&up), 0, "nothing pressed the element");

    let down = PointerDownThemeAnimation::create();
    let _storyboard = begin(&down, &sut);
    scene.frame(0);
    scene.frame(200);
    let scale = || f64_property(&theme_layer::transform(&sut), PROP_COMPOSITETRANSFORM_SCALEX);
    assert_near(scale(), 0.97);
    assert_eq!(timelines(&up), 2);

    let _storyboard = begin(&up, &sut);
    scene.frame(200);
    scene.frame(550);
    assert_near(scale(), 1.0);
    assert_eq!(timelines(&up), 0, "the element is at rest again");
    assert!(render_transform(&sut).ptr_eq(&of_the_app));
    assert_eq!(f64_property(&of_the_app, PROP_COMPOSITETRANSFORM_SCALEX), 0.5);
    assert_eq!(f64_property(&of_the_app, PROP_COMPOSITETRANSFORM_CENTERX), 0.0);
}

/// All of them share the layer: the press leaves a centre in it, the others bring an origin.
#[test]
fn a_press_does_not_move_the_middle_of_another_animation() {
    for name in ["DragItem", "DropTargetItem", "DrillIn", "DrillOut"] {
        for (still_pressed, wait) in [(false, 0), (true, 0), (true, 300)] {
            let what = format!("{name} after {wait} ms, still pressed: {still_pressed}");
            let (scene, sut) = layer_setup();
            let second = border();
            support::append_child(&sut.parent().expect("the page"), &second);
            // The left end of the element. The right one is as far from the middle, so the middle stays.
            let left = |at: &str| {
                let (first, last) = (visual_point(&sut, 0.0, 0.0), visual_point(&sut, 100.0, 100.0));
                for (first, last) in [(first.0, last.0), (first.1, last.1)] {
                    assert!((first + last - 100.0).abs() < 0.01, "{what}, {at}: {first} to {last}");
                }
                f64::from(first.0)
            };
            let press = |start: u64| {
                let storyboard = begin(&PointerDownThemeAnimation::create(), &sut);
                for time in (0..=200).step_by(20) {
                    scene.frame(start + time);
                    left("the press");
                }
                assert_near(left("the press"), 1.5);
                storyboard
            };
            let down = press(100);
            if !still_pressed {
                Storyboard::stop(&down).expect("stop");
            }
            let animation = configured(name, &sut, &second, &second, &second);
            set_if_present(&animation, "BeginTime", Value::Struct(StructValue::TimeSpan(wait * 10_000)));
            let storyboard = begin(&animation, &sut);
            let mut moved = false;
            for time in (0..=1400).step_by(20) {
                scene.frame(1000 + time);
                moved |= left(&format!("at {time} ms")).abs() > 1.6;
            }
            assert!(moved, "{what}");
            // The other way round.
            let again = press(3000);
            for storyboard in [storyboard, again, down] {
                Storyboard::stop(&storyboard).expect("stop");
                scene.frame(4000);
                left("after a stop");
            }
            assert_eq!(visual_point(&sut, 0.0, 0.0), (0.0, 0.0), "{what}: at rest");
        }
    }
}

/// Success criterion 4 of phase 14: every theme animation is a timeline (`DynamicTimeline.cpp`).
#[test]
fn a_storyboard_takes_every_theme_animation_and_no_element() {
    for (name, ..) in THEME_ANIMATIONS {
        let animation = activate(&format!("Microsoft.UI.Xaml.Media.Animation.{name}ThemeAnimation"))
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let storyboard = Storyboard::create();
        assert_eq!(Storyboard::add_child(&storyboard, &animation), Ok(()), "{name}");
        assert!(DynamicTimeline::is_dynamic_timeline(&animation), "{name}");
        assert!(Storyboard::children(&storyboard)[0].ptr_eq(&animation), "{name}");
        let refused = Storyboard::add_child(&storyboard, &border());
        assert_eq!(refused, Err(StoryboardError::InvalidArgument), "{name}: an element");
    }
}

/// T-14-19: what a theme animation made goes with it, whether it never began, is stopped while it
/// plays or at its end, or is thrown away while it plays.
#[test]
fn a_theme_animation_leaves_no_object_behind() {
    for (name, duration, _) in THEME_ANIMATIONS {
        for (time, stop) in [(None, false), (Some(20), true), (Some(20), false), (Some(duration + 50), true)] {
            let what = format!("{name} at {time:?} ms, stopped: {stop}");
            let (scene, sut) = layer_setup();
            let (second, third) = (border(), border());
            for part in [&second, &third] {
                support::append_child(&sut.parent().expect("the page"), part);
            }
            scene.frame(0);
            if name == "PointerUp" {
                support::set_f64(&theme_layer::transform(&sut), PROP_COMPOSITETRANSFORM_SCALEX, 0.97);
            }
            let animation = configured(name, &sut, &second, &sut, &third);
            let mut objects = vec![animation.downgrade()];
            let Some(time) = time else {
                drop(animation);
                assert!(objects[0].upgrade().is_none(), "{what}");
                continue;
            };
            let storyboard = begin(&animation, &sut);
            objects.push(storyboard.downgrade());
            objects.push(generated(&animation).downgrade());
            objects.extend(Storyboard::children(&generated(&animation)).iter().map(Strong::downgrade));
            assert!(objects.len() > 3, "{what}: it made timelines");
            scene.frame(1000);
            scene.frame(1000 + time);
            if stop {
                Storyboard::stop(&storyboard).expect("stop");
            }
            drop((animation, storyboard));
            scene.frame(1000 + duration + 100);
            if !stop {
                // It holds its end on the parts until these go too.
                scene.host(&border());
                drop((sut, second, third));
            }
            scene.frame(1000 + duration + 200);
            let left = objects.iter().filter(|object| object.upgrade().is_some()).count();
            assert_eq!(left, 0, "{what}: objects left");
        }
    }
}

/// What the timelines of a storyboard say at their end: target, property and value.
fn end_values(storyboard: &DependencyObject) -> Vec<(Strong<DependencyObject>, PropertyIndex, Value)> {
    let of = |timeline: &Strong<DependencyObject>| {
        let (target, property) = uno_anim::lookup_target(timeline).expect("a target");
        let is_double = is_type(timeline, TYPE_DOUBLEANIMATIONUSINGKEYFRAMES);
        let (frames, value) = if is_double {
            (key_frames(timeline), PROP_DOUBLEKEYFRAME_VALUE)
        } else {
            (object_key_frames(timeline), PROP_OBJECTKEYFRAME_VALUE)
        };
        let last = frames.iter().max_by_key(|frame| key_time_ms(frame)).expect("a key frame");
        (target, property, last.get_value(PropertyIndex(value)))
    };
    Storyboard::children(storyboard).iter().map(of).collect()
}

#[test]
fn the_end_state_of_each_theme_animation_has_no_length_and_the_same_end() {
    for (name, ..) in THEME_ANIMATIONS {
        let (scene, sut) = layer_setup();
        let (second, third) = (border(), border());
        for part in [&second, &third] {
            support::append_child(&sut.parent().expect("the page"), part);
        }
        scene.frame(0);
        let animation = configured(name, &sut, &second, &third, &third);
        Storyboard::set_target(&animation, &sut).expect("target");
        if name == "PointerUp" {
            let layer = theme_layer::transform(&sut);
            support::set_f64(&layer, PROP_COMPOSITETRANSFORM_SCALEX, 0.97);
        }
        let played = DynamicTimeline::generate(&animation, false).expect("play");
        let end = DynamicTimeline::generate(&animation, true).expect("end state");
        assert!(Storyboard::duration_seconds(&played).expect("an end") > 0.1, "{name}");
        assert_eq!(Storyboard::duration_seconds(&end), Some(0.0), "{name}");
        for timeline in Storyboard::children(&end) {
            assert_eq!(Storyboard::duration_seconds(&timeline), Some(0.0), "{name}");
            assert_eq!(begin_time_ms(&timeline), 0, "{name}");
        }
        if name == "SwipeHint" {
            // It comes back to where it was, so WinUI has nothing to say here.
            assert!(Storyboard::children(&end).is_empty());
            continue;
        }
        let (played, end) = (end_values(&played), end_values(&end));
        assert_eq!(played.len(), end.len(), "{name}");
        for ((target, property, value), (end_target, end_property, end_value)) in played.iter().zip(&end) {
            assert!(target.ptr_eq(end_target), "{name}");
            assert_eq!((property, value), (end_property, end_value), "{name}");
        }
    }
}

/// The begin of an app or a page plays, and a name that is not there is an error.
#[test]
fn a_storyboard_of_a_page_plays_its_theme_animations() {
    let (scene, sut) = layer_setup();
    let page = uno_element::UserControl::create();
    uno_element::register_name(&page, "part", &sut).expect("register name");
    let animation = FadeOutThemeAnimation::create();
    set_if_present(&animation, "TargetName", Value::Str("nowhere".into()));
    let storyboard = Storyboard::create();
    storyboard.set_parent(Some(&page));
    Storyboard::add_child(&storyboard, &animation).expect("a timeline");
    assert_eq!(
        Storyboard::begin(&storyboard),
        Err(StoryboardError::InvalidTarget("nowhere".into()))
    );
    set_if_present(&animation, "TargetName", Value::Str("".into()));
    assert_eq!(Storyboard::begin(&storyboard), Err(StoryboardError::NoTarget));

    // The name of the type comes before the attached one, and a target object before both.
    Storyboard::set_target_name(&animation, "part").expect("attached name");
    for round in 0..2u64 {
        let start = 1000 * (round + 1);
        Storyboard::begin(&storyboard).expect("begin");
        scene.frame(start);
        assert_near(visual_opacity(&sut), 1.0);
        scene.frame(start + 83);
        let half = visual_opacity(&sut);
        assert!(half > 0.01 && half < 0.99, "{half}");
        scene.frame(start + 300);
        assert_near(visual_opacity(&sut), 0.0);
        Storyboard::stop(&storyboard).expect("stop");
        scene.frame(start + 400);
        assert_near(visual_opacity(&sut), 1.0);
        set_if_present(&animation, "TargetName", Value::Str("part".into()));
        Storyboard::set_target_name(&animation, "nowhere").expect("attached name");
    }
    let other = border();
    Storyboard::set_target(&animation, &other).expect("target");
    Storyboard::begin(&storyboard).expect("begin");
    scene.frame(5000);
    scene.frame(5300);
    assert_eq!((layer_opacity(&other), layer_opacity(&sut)), (0.0, 1.0));
}
