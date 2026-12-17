//! Layout-pass theme transitions (ANIM-03 part 2, D-07): Entrance, AddDelete, Reposition and
//! Reorder run from the layout pass on the fake clock, leaving elements animate out through a
//! `TransitionTarget`, and final layout slots are identical with and without transitions.
//!
//! Ported from Uno's runtime tests:
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Animation/Given_TransitionTarget.cs
//!
//! XAML-built trees are translated to code-built trees with citations (D-12). Time comes from
//! `composition_target::frame(now_ns)` on the test root (the fake clock), never a wall clock.
//! Where WinUI animates the internal `TransitionTarget` layer, this port targets the element
//! (Opacity) and a `CompositeTransform` on `RenderTransform`; those rows note the adaptation.

mod support;

use uno_base::Strong;
use uno_element::{
    Border, EntranceThemeTransition, Panel, RepositionThemeTransition, StackPanel,
    TransitionCollection, TransitionKind, UIElement, UIElementCollection, activate,
    composition_target, is_transitioning, layout_transition,
};
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, RectF, SizeF};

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

    fn host(&self, content: &Strong<DependencyObject>) {
        self.root.set_content(content);
    }

    fn layout(&self) {
        self.root.layout().expect("layout pass");
    }

    /// Runs one frame at `now_ms` on the fake clock (time tick -> layout -> visual sync).
    fn frame(&self, now_ms: u64) {
        composition_target::frame(
            &self.root.content_root(),
            &self.factory,
            now_ms * 1_000_000,
        )
        .expect("frame");
    }
}

fn set_object(element: &DependencyObject, property: u32, object: &Strong<DependencyObject>) {
    element
        .set_value(PropertyIndex(property), Value::Object(object.clone()))
        .expect("object property");
}

fn f64_property(element: &DependencyObject, property: u32) -> f64 {
    match element.get_value(PropertyIndex(property)) {
        Value::F64(value) => value,
        _ => 0.0,
    }
}

fn opacity(element: &DependencyObject) -> f64 {
    match element.get_value(PropertyIndex(PROP_UIELEMENT_OPACITY)) {
        Value::F64(value) => value,
        _ => 1.0,
    }
}

/// The element's `RenderTransform` `CompositeTransform` translation `(TranslateX, TranslateY)`;
/// `(0, 0)` when no `CompositeTransform` is installed.
fn translate(element: &DependencyObject) -> (f64, f64) {
    match element.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM)) {
        Value::Object(transform)
            if transform.type_index() == TypeIndex(TYPE_COMPOSITETRANSFORM) =>
        {
            (
                f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX),
                f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
            )
        }
        _ => (0.0, 0.0),
    }
}

fn slot(element: &DependencyObject) -> RectF {
    UIElement::layout_slot(element).expect("element was arranged")
}

fn red_brush() -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    brush
        .set_value(
            PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(Color {
                a: 255,
                r: 255,
                g: 0,
                b: 0,
            })),
        )
        .expect("color");
    brush
}

fn red_border(height: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 100.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
    set_object(&border, PROP_BORDER_BACKGROUND, &red_brush());
    border
}

fn append_child(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append child");
}

fn insert_child(parent: &Strong<DependencyObject>, index: u32, child: &Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    UIElementCollection::insert_at(&children, index, Value::Object(child.clone()))
        .expect("insert child");
}


fn transition_collection(transition: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let collection = TransitionCollection::create();
    TransitionCollection::add(&collection, transition).expect("add transition");
    collection
}


// ---- Task 1 (tracer): EntranceThemeTransition on the layout pass --------------------------

#[test]
fn tracer_entrance_transition_fades_and_slides_an_entering_element() {
    let scene = Scene::new();
    let panel = StackPanel::create();
    scene.host(&panel);
    scene.layout();

    let child = red_border(20.0);
    let entrance = EntranceThemeTransition::create();
    EntranceThemeTransition::set_from_vertical_offset(&entrance, 24.0).expect("offset");
    set_object(
        &child,
        PROP_UIELEMENT_TRANSITIONS,
        &transition_collection(&entrance),
    );
    append_child(&panel, &child);

    // The layout pass drives the transition: after the entering child's first arrange the
    // entrance storyboard has started with its first frame applied.
    scene.layout();
    assert!(is_transitioning(&child), "the entering element is transitioning");
    assert_eq!(opacity(&child), 0.0, "starts transparent");
    assert_eq!(translate(&child), (0.0, 24.0), "starts at FromVerticalOffset");
    let initial_slot = slot(&child);
    assert_eq!(
        initial_slot,
        RectF {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 20.0
        }
    );

    // A sibling inserted above during the animation does not move the transitioning child:
    // measure_core/arrange_core freeze it at the transition target slot.
    let sibling = red_border(20.0);
    insert_child(&panel, 0, &sibling);

    scene.frame(0);
    assert_eq!(opacity(&child), 0.0);
    assert_eq!(translate(&child), (0.0, 24.0));
    assert_eq!(slot(&child), initial_slot, "layout slot frozen during the transition");

    scene.frame(150);
    let mid_opacity = opacity(&child);
    assert!(
        mid_opacity > 0.2 && mid_opacity < 0.8,
        "mid-way opacity, got {mid_opacity}"
    );
    let mid_translate = translate(&child).1;
    assert!(
        mid_translate > 0.0 && mid_translate < 24.0,
        "mid-way translate, got {mid_translate}"
    );
    assert_eq!(slot(&child), initial_slot, "layout slot still frozen mid-animation");

    scene.frame(300);
    assert!(!is_transitioning(&child), "the transition completed");
    assert!(
        (opacity(&child) - 1.0).abs() < 0.001,
        "ends opaque, got {}",
        opacity(&child)
    );
    assert_eq!(translate(&child), (0.0, 0.0), "ends at rest");
}

#[test]
fn entrance_transition_defaults_and_activation() {
    let entrance = EntranceThemeTransition::create();
    assert_eq!(EntranceThemeTransition::from_horizontal_offset(&entrance), 0.0);
    assert_eq!(EntranceThemeTransition::from_vertical_offset(&entrance), 28.0);
    assert!(!EntranceThemeTransition::is_staggering_enabled(&entrance));

    let reposition = RepositionThemeTransition::create();
    assert!(RepositionThemeTransition::is_staggering_enabled(&reposition));

    let expected = [
        (
            "Microsoft.UI.Xaml.Media.Animation.EntranceThemeTransition",
            TransitionKind::Entrance,
        ),
        (
            "Microsoft.UI.Xaml.Media.Animation.AddDeleteThemeTransition",
            TransitionKind::AddDelete,
        ),
        (
            "Microsoft.UI.Xaml.Media.Animation.RepositionThemeTransition",
            TransitionKind::Reposition,
        ),
        (
            "Microsoft.UI.Xaml.Media.Animation.ReorderThemeTransition",
            TransitionKind::Reorder,
        ),
    ];
    for (name, kind) in expected {
        let object = activate(name).unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(layout_transition::transition_kind(&object), Some(kind), "{name}");
    }
    assert_eq!(
        layout_transition::transition_kind(&entrance),
        Some(TransitionKind::Entrance)
    );
}

#[test]
fn entrance_transition_on_container_transitions_animates_entering_child() {
    let scene = Scene::new();
    let panel = StackPanel::create();
    let entrance = EntranceThemeTransition::create();
    EntranceThemeTransition::set_from_horizontal_offset(&entrance, 32.0).expect("offset");
    EntranceThemeTransition::set_from_vertical_offset(&entrance, 0.0).expect("offset");
    set_object(
        &panel,
        PROP_PANEL_CHILDRENTRANSITIONS,
        &transition_collection(&entrance),
    );
    scene.host(&panel);
    scene.layout();

    let child = red_border(20.0);
    append_child(&panel, &child);
    scene.layout();

    assert!(is_transitioning(&child));
    assert_eq!(opacity(&child), 0.0);
    assert_eq!(translate(&child), (32.0, 0.0));

    scene.frame(0);
    scene.frame(150);
    let mid = opacity(&child);
    assert!(mid > 0.2 && mid < 0.8, "mid-way opacity, got {mid}");
    scene.frame(300);
    assert!((opacity(&child) - 1.0).abs() < 0.001);
    assert_eq!(translate(&child), (0.0, 0.0));
}

#[test]
fn no_transition_immediate() {
    let scene = Scene::new();
    let panel = StackPanel::create();
    scene.host(&panel);
    scene.layout();

    let child = red_border(20.0);
    append_child(&panel, &child);
    scene.layout();

    assert!(!is_transitioning(&child), "no transition is declared");
    assert_eq!(opacity(&child), 1.0, "appears immediately");
    assert_eq!(translate(&child), (0.0, 0.0));
    assert_eq!(
        slot(&child),
        RectF {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 20.0
        }
    );
}

