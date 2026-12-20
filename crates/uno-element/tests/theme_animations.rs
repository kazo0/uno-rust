//! Theme animations and theme transitions (ANIM-03, D-07).
//!
//! Ported from Uno's runtime tests:
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ThemeAnimation.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ThemeGeneratorHelper.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ThemeGeneratedTimeline.cs
//!
//! XAML-built trees are translated to code-built trees with citations (D-12). Time comes from
//! `composition_target::frame(now_ns)` on the test root (the fake clock), never a wall clock.
//! Where WinUI animates the internal `TransitionTarget` layer, this port targets the element
//! (Opacity) and a `CompositeTransform` on `RenderTransform`; those rows note the adaptation.

mod support;

use uno_anim::{
    DoubleAnimationUsingKeyFrames, KeySpline, LinearDoubleKeyFrame, ObjectAnimationUsingKeyFrames,
    SplineDoubleKeyFrame, Storyboard, StoryboardError,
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
    Border, BrushTransition, CompositeTransform, ContentPresenter, ContentThemeTransition,
    DragItemThemeAnimation, DragOverThemeAnimation, DrillInThemeAnimation,
    DrillOutThemeAnimation, DropTargetItemThemeAnimation, EdgeUIThemeTransition,
    FadeInThemeAnimation, FadeOutThemeAnimation, Grid, NavigationTransitionInfo,
    PaneThemeTransition, PointerDownThemeAnimation, PointerUpThemeAnimation,
    PopInThemeAnimation, PopOutThemeAnimation, PopupThemeTransition,
    RepositionThemeAnimation, ScalarTransition, SplitCloseThemeAnimation,
    SplitOpenThemeAnimation, StackPanel, SwipeBackThemeAnimation, SwipeHintThemeAnimation,
    ThemeAnimationBase, Transition, TransitionCollection, Vector3Transition, activate,
    composition_target,
};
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
    let border = border_with_opacity(&scene, 0.0);

    let animation = FadeInThemeAnimation::create();
    ThemeAnimationBase::begin(&animation, &border).expect("begin");
    scene.frame(0);
    assert_eq!(opacity(&border), 0.0, "fade-in starts at the base opacity");
    scene.frame(167);
    assert!(
        (opacity(&border) - 1.0).abs() < 0.001,
        "fade-in ends at 1.0, got {}",
        opacity(&border)
    );
    assert!(border.is_animated(PropertyIndex(PROP_UIELEMENT_OPACITY)));

    ThemeAnimationBase::stop(&animation).expect("stop");
    scene.frame(200);
    assert_eq!(opacity(&border), 0.0, "stopping restores the base value");
}

#[test]
fn when_fade_out_theme_animation_animates_opacity() {
    let scene = Scene::new();
    let border = border_with_opacity(&scene, 1.0);

    let animation = FadeOutThemeAnimation::create();
    ThemeAnimationBase::begin(&animation, &border).expect("begin");
    scene.frame(0);
    assert_eq!(opacity(&border), 1.0, "fade-out starts at the base opacity");
    scene.frame(167);
    assert!(
        opacity(&border).abs() < 0.001,
        "fade-out ends at 0.0, got {}",
        opacity(&border)
    );

    ThemeAnimationBase::stop(&animation).expect("stop");
    scene.frame(200);
    assert_eq!(opacity(&border), 1.0, "stopping restores the base value");
}

// ---- Tracer: fade on the fake clock + offset translate on CompositeTransform ----------------

#[test]
fn tracer_fade_in_theme_animation_fades_opacity_on_the_fake_clock() {
    let scene = Scene::new();
    let border = border_with_opacity(&scene, 0.0);

    let animation = FadeInThemeAnimation::create();
    ThemeAnimationBase::begin(&animation, &border).expect("begin");

    scene.frame(1_000);
    assert_eq!(opacity(&border), 0.0);
    scene.frame(1_083);
    let mid = opacity(&border);
    assert!(
        mid > 0.3 && mid < 0.7,
        "fade-in should be mid-way at 83ms, got {mid}"
    );
    scene.frame(1_167);
    assert!((opacity(&border) - 1.0).abs() < 0.001);
    assert_eq!(
        Storyboard::get_current_state(&ThemeAnimationBase::storyboard(&animation).expect("sb")),
        uno_anim::ClockState::Filling
    );

    // FadeOut reverses from the animated (local) base value.
    let out = FadeOutThemeAnimation::create();
    ThemeAnimationBase::begin(&out, &border).expect("begin out");
    scene.frame(2_000);
    assert!((opacity(&border) - 1.0).abs() < 0.001);
    scene.frame(2_167);
    assert!(opacity(&border).abs() < 0.001);
}

#[test]
fn tracer_from_offset_translates_the_composite_transform() {
    let scene = Scene::new();
    let border = border_with_opacity(&scene, 1.0);

    let storyboard = generate(
        TAS_DRAGBETWEENENTER,
        TA_DRAGBETWEENENTER_AFFECTED,
        false,
        (10.0, 20.0),
        (0.0, 0.0),
        &border,
    );
    let transform = render_transform(&border);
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
    ThemeAnimationBase::begin(&animation, &border).expect("begin");
    let transform = render_transform(&border);
    scene.frame(0);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX),
        40.0,
        "PopIn's default FromHorizontalOffset is 40"
    );
    assert_eq!(opacity(&border), 0.0);
    scene.frame(167);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX),
        0.0
    );
    assert!((opacity(&border) - 1.0).abs() < 0.001);
}

#[test]
fn when_pop_out_fades_out() {
    let scene = Scene::new();
    let border = border();
    let animation = PopOutThemeAnimation::create();
    ThemeAnimationBase::begin(&animation, &border).expect("begin");
    scene.frame(0);
    assert!((opacity(&border) - 1.0).abs() < 0.001);
    scene.frame(167);
    assert!(opacity(&border).abs() < 0.001);
}

#[test]
fn when_pointer_down_and_pointer_up_scale_the_composite_transform() {
    let scene = Scene::new();
    let border = border();
    scene.host(&border);
    scene.frame(0); // layout so the element has an actual size

    let down = PointerDownThemeAnimation::create();
    ThemeAnimationBase::begin(&down, &border).expect("begin down");
    let transform = render_transform(&border);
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
    ThemeAnimationBase::begin(&up, &border).expect("begin up");
    scene.frame(200);
    scene.frame(550);
    assert!(
        (f64_property(&transform, PROP_COMPOSITETRANSFORM_SCALEX) - 1.0).abs() < 0.001
    );
    assert!(
        !matches!(
            border.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM)),
            Value::Object(_)
        ),
        "PointerUp's Completed handler removes the RenderTransform"
    );
}

/// Stopped PointerUp runs never fire Completed; their completion links must not pile up (WR-03).
#[test]
fn pointer_up_stop_does_not_accumulate_links() {
    let scene = Scene::new();
    let border = border();
    scene.host(&border);
    scene.frame(0);

    let down = PointerDownThemeAnimation::create();
    ThemeAnimationBase::begin(&down, &border).expect("begin down");
    scene.frame(0);
    scene.frame(200);

    let up = PointerUpThemeAnimation::create();
    for _ in 0..50 {
        ThemeAnimationBase::begin(&up, &border).expect("begin up");
        ThemeAnimationBase::stop(&up).expect("stop up");
    }
    let links = PointerUpThemeAnimation::pending_link_count();
    assert!(links <= 1, "PointerUp completion links stay bounded, got {links}");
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
    ThemeAnimationBase::begin(&animation, &border).expect("begin");
    let transform = render_transform(&border);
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
    ThemeAnimationBase::begin(&animation, &border).expect("begin");
    let transform = render_transform(&border);
    scene.frame(0);
    scene.frame(240);
    assert!(
        (f64_property(&transform, PROP_COMPOSITETRANSFORM_SCALEX) - 1.05).abs() < 0.001
    );
    assert!((f64_property(&transform, PROP_COMPOSITETRANSFORM_SCALEY) - 1.05).abs() < 0.001);
    assert!((opacity(&border) - 0.65).abs() < 0.001);
    assert_eq!(
        point_property(&border, PROP_UIELEMENT_RENDERTRANSFORMORIGIN),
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
    ThemeAnimationBase::begin(&animation, &border).expect("begin");
    let transform = render_transform(&border);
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
    ThemeAnimationBase::begin(&animation, &entrance).expect("begin");
    let entrance_transform = render_transform(&entrance);
    let exit_transform = render_transform(&exit);

    scene.frame(0);
    assert_eq!(f64_property(&exit_transform, PROP_COMPOSITETRANSFORM_SCALEX), 1.0);
    assert_eq!(opacity(&exit), 1.0);
    assert!((f64_property(&entrance_transform, PROP_COMPOSITETRANSFORM_SCALEX) - 0.94).abs() < 0.001);
    assert_eq!(opacity(&entrance), 0.0);
    assert_eq!(
        point_property(&entrance, PROP_UIELEMENT_RENDERTRANSFORMORIGIN),
        (0.5, 0.5)
    );

    scene.frame(100);
    assert!((f64_property(&exit_transform, PROP_COMPOSITETRANSFORM_SCALEX) - 1.04).abs() < 0.001);
    assert_eq!(opacity(&exit), 0.0);

    scene.frame(533);
    assert!((opacity(&entrance) - 1.0).abs() < 0.001);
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
    ThemeAnimationBase::begin(&animation, &entrance).expect("begin");
    let entrance_transform = render_transform(&entrance);
    let exit_transform = render_transform(&exit);

    scene.frame(0);
    assert!((f64_property(&entrance_transform, PROP_COMPOSITETRANSFORM_SCALEX) - 1.06).abs() < 0.001);
    assert_eq!(opacity(&entrance), 0.0);
    scene.frame(100);
    assert!((f64_property(&exit_transform, PROP_COMPOSITETRANSFORM_SCALEX) - 0.96).abs() < 0.001);
    assert_eq!(opacity(&exit), 0.0);
    scene.frame(533);
    assert!((f64_property(&entrance_transform, PROP_COMPOSITETRANSFORM_SCALEX) - 1.0).abs() < 0.001);
    assert!((opacity(&entrance) - 1.0).abs() < 0.001);
}

#[test]
fn when_drop_target_item_scales() {
    let scene = Scene::new();
    let border = border();
    let animation = DropTargetItemThemeAnimation::create();
    ThemeAnimationBase::begin(&animation, &border).expect("begin");
    let transform = render_transform(&border);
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

    ThemeAnimationBase::begin(&animation, &opened).expect("begin");
    let storyboard = ThemeAnimationBase::storyboard(&animation).expect("storyboard");
    assert_eq!(Storyboard::children(&storyboard).len(), 5);
    let clip_scale = Storyboard::children(&storyboard)[0].clone();
    let clip_transform = Storyboard::target(&clip_scale).expect("clip transform");
    let content_transform = render_transform(&content);

    scene.frame(0);
    assert_eq!(opacity(&opened), 1.0);
    assert_eq!(
        f64_property(&content_transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        -20.0
    );
    assert_eq!(opacity(&closed), 1.0);
    assert!((f64_property(&clip_transform, PROP_COMPOSITETRANSFORM_SCALEY) - 0.5).abs() < 0.001);

    scene.frame(83);
    assert!((opacity(&closed) - 0.5).abs() < 0.001);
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

    ThemeAnimationBase::begin(&animation, &opened).expect("begin");
    let storyboard = ThemeAnimationBase::storyboard(&animation).expect("storyboard");
    assert_eq!(Storyboard::children(&storyboard).len(), 6);
    let clip_scale = Storyboard::children(&storyboard)[0].clone();
    let clip_transform = Storyboard::target(&clip_scale).expect("clip transform");
    let content_transform = render_transform(&content);

    scene.frame(0);
    assert_eq!(opacity(&opened), 1.0);
    assert_eq!(opacity(&content), 1.0);
    assert_eq!(opacity(&closed), 0.0);
    assert!((f64_property(&clip_transform, PROP_COMPOSITETRANSFORM_SCALEY) - 1.0).abs() < 0.001);

    scene.frame(167);
    assert!(opacity(&opened).abs() < 0.001);
    assert!(opacity(&content).abs() < 0.001);
    assert!((opacity(&closed) - 1.0).abs() < 0.001);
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
    ThemeAnimationBase::begin(&animation, &border).expect("begin");
    let transform = render_transform(&border);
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
    ThemeAnimationBase::begin(&animation, &border).expect("begin");
    let transform = render_transform(&border);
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
    let border = border_with_opacity(&scene, 0.0);
    // A page scope owns the name; the theme animation sits in the template/page scope.
    let page = uno_element::UserControl::create();
    scene.host(&page);
    uno_element::register_name(&page, "fade_target", &border).expect("register name");
    let animation = FadeInThemeAnimation::create();
    animation.set_parent(Some(&page));
    animation
        .set_value(
            PropertyIndex(PROP_FADEINTHEMEANIMATION_TARGETNAME),
            Value::Str("fade_target".into()),
        )
        .expect("target name");
    ThemeAnimationBase::begin_by_name(&animation).expect("begin by name");
    scene.frame(0);
    scene.frame(167);
    assert!((opacity(&border) - 1.0).abs() < 0.001);

    let missing = FadeOutThemeAnimation::create();
    missing.set_parent(Some(&page));
    missing
        .set_value(
            PropertyIndex(PROP_FADEOUTTHEMEANIMATION_TARGETNAME),
            Value::Str("missing_target".into()),
        )
        .expect("target name");
    assert_eq!(
        ThemeAnimationBase::begin_by_name(&missing),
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
    // Adapted: the target is the element itself (no TransitionTarget layer).
    let target = Storyboard::target(&timeline).expect("target");
    assert!(target.ptr_eq(&border));
    assert_eq!(
        Storyboard::target_property_index(&timeline),
        Some(PropertyIndex(PROP_UIELEMENT_OPACITY))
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
    let transform = render_transform(&border);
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
        Some(PropertyIndex(PROP_UIELEMENT_OPACITY))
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
        Some(PropertyIndex(PROP_UIELEMENT_OPACITY))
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
    let transform = render_transform(&border);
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

    // Adapted: the clip-layer origin has no target property in the API model yet
    // (TransitionTarget lands in plan 04-12), so it is recorded on the helper instead of
    // producing a second timeline.
    let children = Storyboard::children(&storyboard);
    assert_eq!(children.len(), 1);
    assert_eq!(helper.clip_origin(), Some((0.25, 0.75)));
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
        point_property(&border, PROP_UIELEMENT_RENDERTRANSFORMORIGIN),
        (0.5, 0.5),
        "applied on the first tick"
    );
    scene.frame(100);
    assert_eq!(
        point_property(&border, PROP_UIELEMENT_RENDERTRANSFORMORIGIN),
        (0.5, 0.5),
        "held after the zero duration"
    );

    Storyboard::stop(&storyboard).expect("stop");
    scene.frame(200);
    assert_eq!(
        point_property(&border, PROP_UIELEMENT_RENDERTRANSFORMORIGIN),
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
    let transform = render_transform(&border);

    Storyboard::begin(&storyboard).expect("begin");
    scene.frame(0);
    scene.frame(600);
    assert!((f64_property(&transform, PROP_COMPOSITETRANSFORM_SCALEX) - 1.05).abs() < 0.001);
    assert!((f64_property(&transform, PROP_COMPOSITETRANSFORM_SCALEY) - 1.05).abs() < 0.001);
    assert!((opacity(&border) - 0.65).abs() < 0.001);
    assert_eq!(
        point_property(&border, PROP_UIELEMENT_RENDERTRANSFORMORIGIN),
        (0.5, 0.5)
    );

    Storyboard::stop(&storyboard).expect("stop");
    scene.frame(700);
    assert!((f64_property(&transform, PROP_COMPOSITETRANSFORM_SCALEX) - 1.0).abs() < 0.001);
    assert!((opacity(&border) - 1.0).abs() < 0.001);
    assert_eq!(
        point_property(&border, PROP_UIELEMENT_RENDERTRANSFORMORIGIN),
        (0.0, 0.0)
    );
}

fn assert_origin(timeline: &DependencyObject, border: &Strong<DependencyObject>, origin: (f64, f64)) {
    let target = Storyboard::target(timeline).expect("origin target");
    assert!(target.ptr_eq(border));
    assert_eq!(
        Storyboard::target_property_index(timeline),
        Some(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORMORIGIN))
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
    let transform = render_transform(border);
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
    let transform = render_transform(&border);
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
    assert_eq!(opacity(&border), 0.0);
    scene.frame(167);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX),
        0.0
    );
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        0.0
    );
    assert!((opacity(&border) - 1.0).abs() < 0.001);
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
    let transform = render_transform(&border);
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
    let transform = render_transform(&border);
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
    let transform = render_transform(&incoming_border);
    Storyboard::begin(&incoming[0]).expect("begin incoming");
    scene.frame(0);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        28.0
    );
    assert_eq!(opacity(&incoming_border), 0.0);
    scene.frame(200);
    assert_eq!(
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
        0.0
    );
    assert!((opacity(&incoming_border) - 1.0).abs() < 0.001);

    let outgoing_border = border();
    let outgoing =
        ContentThemeTransition::storyboards(&transition, &outgoing_border, TRIGGER_UNLOAD);
    assert_eq!(outgoing.len(), 1);
    Storyboard::begin(&outgoing[0]).expect("begin outgoing");
    scene.frame(300);
    assert!((opacity(&outgoing_border) - 1.0).abs() < 0.001);
    scene.frame(467);
    assert!(opacity(&outgoing_border).abs() < 0.001);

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
