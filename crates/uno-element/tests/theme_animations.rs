//! Theme animations and theme transitions (ANIM-03, D-07).
//!
//! Ported from Uno's runtime tests:
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ThemeAnimation.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_ThemeGeneratorHelper.cs
//!
//! XAML-built trees are translated to code-built trees with citations (D-12). Time comes from
//! `composition_target::frame(now_ns)` on the test root (the fake clock), never a wall clock.

mod support;

use uno_anim::{ClockState, Storyboard};
use uno_base::Strong;
use uno_element::{
    Border, CompositeTransform, FadeInThemeAnimation, FadeOutThemeAnimation, ThemeAnimationBase,
    ThemeGenerator, composition_target,
};
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_COMPOSITETRANSFORM_TRANSLATEX, PROP_COMPOSITETRANSFORM_TRANSLATEY,
    PROP_UIELEMENT_OPACITY, PROP_UIELEMENT_RENDERTRANSFORM, TYPE_DOUBLEANIMATION, TYPE_TIMELINE,
};
use uno_props::{DependencyObject, Value};
use uno_types::SizeF;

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

fn border_with_opacity(scene: &Scene, value: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    support::set_f64(&border, PROP_UIELEMENT_OPACITY, value);
    support::set_f64(&border, uno_meta::tables::PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    support::set_f64(&border, uno_meta::tables::PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    scene.host(&border);
    border
}

fn base_type_index(animation: &DependencyObject) -> u32 {
    // The API-model base chain is the type's declared base (Timeline).
    uno_meta::metadata_api::bases(animation.type_index())
        .next()
        .map_or(0, |base| base.0)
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
        ClockState::Filling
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

    let storyboard = Storyboard::create();
    ThemeGenerator::add_timelines_for_theme_animation(
        uno_element::theme_generator::TAS_DRAGBETWEENENTER,
        uno_element::theme_generator::TA_DRAGBETWEENENTER_AFFECTED,
        None,
        Some(&border),
        false,
        (10.0, 20.0),
        (0.0, 0.0),
        &storyboard,
    );
    let transform = match border.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM)) {
        Value::Object(transform) => transform,
        _ => panic!("theme generator installs a CompositeTransform on RenderTransform"),
    };
    assert_eq!(transform.type_index(), TypeIndex(uno_meta::tables::TYPE_COMPOSITETRANSFORM));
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
    assert_eq!(f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX), 10.0);
    assert_eq!(f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY), 20.0);
    scene.frame(100);
    let mid_x = f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX);
    assert!(mid_x > 0.0 && mid_x < 10.0, "mid translate {mid_x}");
    scene.frame(200);
    assert_eq!(f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX), 0.0);
    assert_eq!(f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY), 0.0);
}
