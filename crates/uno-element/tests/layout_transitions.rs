//! Layout-pass theme transitions (ANIM-03 part 2, D-07): Entrance, AddDelete, Reposition and
//! Reorder run from the layout pass on the fake clock, leaving elements animate out through a
//! `TransitionTarget`, and final layout slots are identical with and without transitions.
//!
//! XAML-built trees are translated to code-built trees with citations (D-12). Time comes from
//! `composition_target::frame(now_ns)` on the test root (the fake clock), never a wall clock.
//! The transitions animate the theme layer (WinUI's internal `TransitionTarget`).

mod support;

use uno_base::{Strong, live_objects};
use uno_element::{
    AddDeleteThemeTransition, Border, CollectionError, EntranceThemeTransition, Grid, Panel,
    ReorderThemeTransition, RepositionThemeTransition, StackPanel, TransitionCollection,
    TransitionTarget, TransitionKind, TranslateTransform, UIElement, UIElementCollection, activate,
    composition_target, is_live, is_transitioning, layout_transition, theme_layer,
};
use uno_gfx::DrawingFactory;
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

/// The opacity of the theme layer, which the transitions animate; `Opacity` is that of the app.
fn opacity(element: &DependencyObject) -> f64 {
    let property = theme_layer::opacity_property(element).expect("a number");
    match element.get_value(property) {
        Value::F64(value) => value,
        _ => 1.0,
    }
}

/// The translation `(TranslateX, TranslateY)` of the theme layer.
fn translate(element: &Strong<DependencyObject>) -> (f64, f64) {
    let transform = theme_layer::transform(element);
    (
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEX),
        f64_property(&transform, PROP_COMPOSITETRANSFORM_TRANSLATEY),
    )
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

fn white_brush() -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    brush
        .set_value(
            PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(Color {
                a: 255,
                r: 255,
                g: 255,
                b: 255,
            })),
        )
        .expect("color");
    brush
}

/// A red 100 x `height` Border.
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

fn remove_child_at(parent: &Strong<DependencyObject>, index: u32) {
    let children = Panel::children(parent).expect("panel children");
    UIElementCollection::remove_at(&children, index).expect("remove child");
}

fn transition_collection(transition: &Strong<DependencyObject>) -> Strong<DependencyObject> {
    let collection = TransitionCollection::create();
    TransitionCollection::add(&collection, transition).expect("add transition");
    collection
}

/// A rendered frame's RGBA8 pixels.
struct Pixels {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl Pixels {
    fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let index = ((y * self.width + x) * 4) as usize;
        [
            self.rgba[index],
            self.rgba[index + 1],
            self.rgba[index + 2],
            self.rgba[index + 3],
        ]
    }

    /// Whether any pixel in `[x0, x1) x [y0, y1)` is reddish (a fading red Border over white).
    fn has_reddish(&self, x0: u32, y0: u32, x1: u32, y1: u32) -> bool {
        (y0..y1.min(self.height)).any(|y| {
            (x0..x1.min(self.width)).any(|x| {
                let [r, g, b, _] = self.pixel(x, y);
                r > 200 && g < 180 && b < 180
            })
        })
    }
}

fn render(scene: &Scene, now_ms: u64) -> Pixels {
    let snapshot = composition_target::frame(
        &scene.root.content_root(),
        &scene.factory,
        now_ms * 1_000_000,
    )
    .expect("frame");
    let (width, height) = snapshot.size_px;
    let mut target = scene
        .factory
        .create_software_target(width, height)
        .expect("software target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    Pixels {
        width,
        height,
        rgba: target.read_pixels(),
    }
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

// ---- Task 2: TransitionTarget keeps leaving elements animating, then releases -------------

#[test]
fn delete_animates_out() {
    let scene = Scene::new();
    let grid = Grid::create();
    set_object(&grid, PROP_PANEL_BACKGROUND, &white_brush());
    let panel = StackPanel::create();
    let add_delete = AddDeleteThemeTransition::create();
    set_object(
        &panel,
        PROP_PANEL_CHILDRENTRANSITIONS,
        &transition_collection(&add_delete),
    );
    append_child(&grid, &panel);
    scene.host(&grid);
    scene.layout();

    let child = red_border(20.0);
    append_child(&panel, &child);
    scene.layout();
    // Let the AddDelete load animation (the add half) finish before removing the child.
    scene.frame(0);
    scene.frame(200);
    let before = render(&scene, 200);
    assert!(before.has_reddish(10, 5, 100, 15), "the child draws before removal");

    remove_child_at(&panel, 0);
    assert_eq!(TransitionTarget::active_count(), 1, "a transition target owns the leave");
    assert!(is_live(&child), "the leaving child stays alive during the out-animation");
    assert!(child.parent().is_some(), "the child stays parented visually");

    // Mid-animation: the child is still drawn (fading) even though it is no longer a child of
    // the panel. The first frame after Begin anchors the storyboard clock at 0, the second
    // advances it.
    scene.frame(0);
    let mid = render(&scene, 50);
    assert!(
        mid.has_reddish(10, 5, 100, 15),
        "the leaving element's record is still drawn while it animates out"
    );
    let mid_opacity = opacity(&child);
    assert!(
        mid_opacity > 0.0 && mid_opacity < 1.0,
        "fading out, got {mid_opacity}"
    );
    assert_eq!(
        slot(&child),
        RectF {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 20.0
        },
        "the leaving element keeps its last layout slot"
    );
}

/// Warms up this scene's frame pipeline (the Skia factory and shared compositor lazily create a
/// few objects on the first frame), so the lifetime assertions below measure only transition
/// objects.
fn warm_up_scene(scene: &Scene) {
    let panel = StackPanel::create();
    scene.host(&panel);
    scene.layout();
    let child = red_border(20.0);
    append_child(&panel, &child);
    scene.layout();
    scene.frame(0);
    scene
        .root
        .content_root()
        .set_root_visual(None)
        .expect("detach root");
    scene.root.pump();
}

#[test]
fn released_after_complete() {
    let scene = Scene::new();
    warm_up_scene(&scene);
    let baseline = live_objects();
    {
        let panel = StackPanel::create();
        let add_delete = AddDeleteThemeTransition::create();
        set_object(
            &panel,
            PROP_PANEL_CHILDRENTRANSITIONS,
            &transition_collection(&add_delete),
        );
        scene.host(&panel);
        scene.layout();

        let child = red_border(20.0);
        append_child(&panel, &child);
        scene.layout();
        // Let the AddDelete add animation finish first.
        scene.frame(0);
        scene.frame(200);

        let weak = child.downgrade();
        remove_child_at(&panel, 0);
        assert_eq!(TransitionTarget::active_count(), 1);

        scene.frame(0);
        scene.frame(50);
        assert_eq!(TransitionTarget::active_count(), 1, "still animating at 50 ms");
        scene.frame(167);
        assert_eq!(TransitionTarget::active_count(), 0, "released on completion");
        assert!(!is_live(&child), "the element left the live tree");
        assert!(child.parent().is_none(), "the element's parent link is cleared");
        // The queued Unloaded raise holds the element until the next pump.
        scene.root.pump();

        scene.root.content_root().set_root_visual(None).expect("detach root");
        scene.root.pump();
        drop(child);
        assert!(
            weak.upgrade().is_none(),
            "the transition target released the leaving element exactly once"
        );
    }
    assert!(
        live_objects() <= baseline,
        "no live object leaked: {} > {baseline}",
        live_objects()
    );
}

#[test]
fn delete_transition_released_on_root_teardown() {
    let scene = Scene::new();
    warm_up_scene(&scene);
    let baseline = live_objects();
    {
        let panel = StackPanel::create();
        let add_delete = AddDeleteThemeTransition::create();
        set_object(
            &panel,
            PROP_PANEL_CHILDRENTRANSITIONS,
            &transition_collection(&add_delete),
        );
        scene.host(&panel);
        scene.layout();

        let child = red_border(20.0);
        append_child(&panel, &child);
        scene.layout();
        // Let the AddDelete add animation finish first.
        scene.frame(0);
        scene.frame(200);

        let weak = child.downgrade();
        remove_child_at(&panel, 0);
        assert_eq!(TransitionTarget::active_count(), 1);

        // The root goes away while the out-animation is still running: the target releases the
        // element instead of stranding it (T-04-33).
        scene.root.content_root().set_root_visual(None).expect("detach root");
        assert_eq!(TransitionTarget::active_count(), 0);
        assert!(!is_live(&child));
        assert!(child.parent().is_none());
        scene.root.pump();
        drop(child);
        assert!(
            weak.upgrade().is_none(),
            "the target released the leaving element on teardown"
        );
    }
    assert!(
        live_objects() <= baseline,
        "no live object leaked: {} > {baseline}",
        live_objects()
    );
}

/// A panel hosting a laid-out red child under an `AddDeleteThemeTransition`, with the add
/// animation finished. Returns `(host grid, panel, child)`.
fn add_delete_fixture(
    scene: &Scene,
) -> (
    Strong<DependencyObject>,
    Strong<DependencyObject>,
    Strong<DependencyObject>,
) {
    let grid = Grid::create();
    let panel = StackPanel::create();
    let add_delete = AddDeleteThemeTransition::create();
    set_object(
        &panel,
        PROP_PANEL_CHILDRENTRANSITIONS,
        &transition_collection(&add_delete),
    );
    append_child(&grid, &panel);
    scene.host(&grid);
    scene.layout();

    let child = red_border(20.0);
    append_child(&panel, &child);
    scene.layout();
    scene.frame(0);
    scene.frame(200);
    (grid, panel, child)
}

/// Re-adding `child` to `new_parent` while its delete fade-out runs keeps it there once the old
/// storyboard's duration has passed (WR-02).
fn assert_readd_survives_old_leave(
    scene: &Scene,
    panel: &Strong<DependencyObject>,
    child: &Strong<DependencyObject>,
    new_parent: &Strong<DependencyObject>,
) {
    remove_child_at(panel, 0);
    assert_eq!(TransitionTarget::active_count(), 1, "a transition target owns the leave");
    scene.frame(0);
    scene.frame(50);

    let children = Panel::children(new_parent).expect("panel children");
    UIElementCollection::append(&children, Value::Object(child.clone()))
        .expect("re-adding a leaving child succeeds");
    scene.layout();

    scene.frame(100);
    scene.frame(500);
    scene.frame(1000);
    assert!(
        child.parent().is_some_and(|parent| parent.ptr_eq(new_parent)),
        "the re-added child stays in its new parent"
    );
    assert!(is_live(child), "the re-added child stays live");
    assert_eq!(TransitionTarget::active_count(), 0, "no target left behind");
}

#[test]
fn readd_during_delete_transition_keeps_child_in_new_parent() {
    let scene = Scene::new();
    let (_grid, panel, child) = add_delete_fixture(&scene);
    assert_readd_survives_old_leave(&scene, &panel, &child, &panel);
}

#[test]
fn readd_to_other_panel_during_delete_transition() {
    let scene = Scene::new();
    let (grid, panel, child) = add_delete_fixture(&scene);
    let other = StackPanel::create();
    append_child(&grid, &other);
    scene.layout();
    assert_readd_survives_old_leave(&scene, &panel, &child, &other);
}

/// A panel hosting `child` under an `AddDeleteThemeTransition`, laid out with the add
/// animation finished. Returns `(host grid, panel)`.
fn add_delete_fixture_with(
    scene: &Scene,
    child: &Strong<DependencyObject>,
) -> (Strong<DependencyObject>, Strong<DependencyObject>) {
    let grid = Grid::create();
    let panel = StackPanel::create();
    let add_delete = AddDeleteThemeTransition::create();
    set_object(
        &panel,
        PROP_PANEL_CHILDRENTRANSITIONS,
        &transition_collection(&add_delete),
    );
    append_child(&grid, &panel);
    scene.host(&grid);
    scene.layout();
    append_child(&panel, child);
    scene.layout();
    scene.frame(0);
    scene.frame(200);
    (grid, panel)
}

#[test]
fn refused_add_keeps_leave_on_cycle() {
    let scene = Scene::new();
    let leaving = StackPanel::create();
    let inner = StackPanel::create();
    append_child(&leaving, &inner);
    let (_grid, panel) = add_delete_fixture_with(&scene, &leaving);
    remove_child_at(&panel, 0);
    assert_eq!(
        TransitionTarget::active_count(),
        1,
        "a transition target owns the leave"
    );

    let inner_children = Panel::children(&inner).expect("inner children");
    assert_eq!(
        UIElementCollection::append(&inner_children, Value::Object(leaving.clone())),
        Err(CollectionError::Cycle)
    );
    assert_eq!(
        TransitionTarget::active_count(),
        1,
        "a refused add keeps the leave"
    );
    assert!(
        leaving.parent().is_some_and(|parent| parent.ptr_eq(&panel)),
        "the refused child keeps its old parent link"
    );
}

#[test]
fn refused_add_keeps_leave_on_replace_all_duplicate() {
    let scene = Scene::new();
    let leaving = StackPanel::create();
    let (_grid, panel) = add_delete_fixture_with(&scene, &leaving);
    remove_child_at(&panel, 0);
    assert_eq!(TransitionTarget::active_count(), 1);

    let other = StackPanel::create();
    let children = Panel::children(&other).expect("other children");
    assert_eq!(
        UIElementCollection::replace_all(
            &children,
            vec![
                Value::Object(leaving.clone()),
                Value::Object(leaving.clone()),
            ],
        ),
        Err(CollectionError::AlreadyParented)
    );
    assert_eq!(
        TransitionTarget::active_count(),
        1,
        "a refused replace_all keeps the leave"
    );
}

#[test]
fn refused_add_keeps_leave_on_replace_all_type_mismatch() {
    let scene = Scene::new();
    let leaving = StackPanel::create();
    let (_grid, panel) = add_delete_fixture_with(&scene, &leaving);
    remove_child_at(&panel, 0);
    assert_eq!(TransitionTarget::active_count(), 1);

    let other = StackPanel::create();
    let children = Panel::children(&other).expect("other children");
    assert_eq!(
        UIElementCollection::replace_all(
            &children,
            vec![
                Value::Object(leaving.clone()),
                Value::Object(red_brush()),
            ],
        ),
        Err(CollectionError::TypeMismatch)
    );
    assert_eq!(
        TransitionTarget::active_count(),
        1,
        "a refused replace_all keeps the leave"
    );
}

#[test]
fn replace_all_readds_leaving_child() {
    let scene = Scene::new();
    let leaving = StackPanel::create();
    let (_grid, panel) = add_delete_fixture_with(&scene, &leaving);
    remove_child_at(&panel, 0);
    assert_eq!(TransitionTarget::active_count(), 1);

    let other = StackPanel::create();
    let children = Panel::children(&other).expect("other children");
    UIElementCollection::replace_all(&children, vec![Value::Object(leaving.clone())])
        .expect("replace_all readds the leaving child");
    assert!(
        leaving.parent().is_some_and(|parent| parent.ptr_eq(&other)),
        "the child is parented to the new owner"
    );
    assert_eq!(
        TransitionTarget::active_count(),
        0,
        "the leave is cancelled once the add commits"
    );
}

#[test]
fn no_transition_leaves_immediately() {
    let scene = Scene::new();
    let panel = StackPanel::create();
    scene.host(&panel);
    scene.layout();

    let child = red_border(20.0);
    append_child(&panel, &child);
    scene.layout();

    remove_child_at(&panel, 0);
    assert!(!is_live(&child), "leaves immediately without a transition");
    assert!(child.parent().is_none());
    assert_eq!(TransitionTarget::active_count(), 0);
}

// ---- Task 3: Reposition and Reorder transitions from layout diffs -------------------------

#[test]
fn reposition_transition_animates_displaced_child() {
    let scene = Scene::new();
    let panel = StackPanel::create();
    let reposition = RepositionThemeTransition::create();
    RepositionThemeTransition::set_is_staggering_enabled(&reposition, false).expect("stagger");
    set_object(
        &panel,
        PROP_PANEL_CHILDRENTRANSITIONS,
        &transition_collection(&reposition),
    );
    scene.host(&panel);
    scene.layout();

    let first = red_border(20.0);
    let second = red_border(20.0);
    append_child(&panel, &first);
    append_child(&panel, &second);
    scene.layout();
    assert_eq!(slot(&first).y, 0.0);
    assert_eq!(slot(&second).y, 20.0);

    // Insert a new child above: the existing children are displaced down by 20.
    let inserted = red_border(20.0);
    insert_child(&panel, 0, &inserted);
    scene.layout();

    assert_eq!(slot(&inserted).y, 0.0);
    assert_eq!(slot(&first).y, 20.0);
    assert_eq!(slot(&second).y, 40.0);
    assert!(is_transitioning(&first), "the displaced child animates");
    assert!(is_transitioning(&second));
    // The layout is already at the new slot; the visual starts at the old slot via translate.
    assert_eq!(translate(&first), (0.0, -20.0));
    assert_eq!(translate(&second), (0.0, -20.0));

    scene.frame(0);
    assert_eq!(translate(&first), (0.0, -20.0));
    scene.frame(100);
    let mid = translate(&first).1;
    assert!(mid > -20.0 && mid < 0.0, "mid-way translate, got {mid}");
    assert_eq!(slot(&first).y, 20.0, "layout is already at the target slot");
    scene.frame(200);
    assert_eq!(translate(&first), (0.0, 0.0));
    assert_eq!(translate(&second), (0.0, 0.0));
    assert!(!is_transitioning(&first));
    assert!(!is_transitioning(&second));
}

#[test]
fn reposition_transition_keeps_final_layout_identical() {
    fn run(with_transition: bool) -> Vec<(f32, f32)> {
        let scene = Scene::new();
        let panel = StackPanel::create();
        if with_transition {
            let reposition = RepositionThemeTransition::create();
            RepositionThemeTransition::set_is_staggering_enabled(&reposition, false)
                .expect("stagger");
            set_object(
                &panel,
                PROP_PANEL_CHILDRENTRANSITIONS,
                &transition_collection(&reposition),
            );
        }
        scene.host(&panel);
        scene.layout();
        let first = red_border(20.0);
        let second = red_border(20.0);
        append_child(&panel, &first);
        append_child(&panel, &second);
        scene.layout();
        let inserted = red_border(20.0);
        insert_child(&panel, 0, &inserted);
        scene.layout();
        scene.frame(0);
        scene.frame(100);
        scene.frame(200);
        [inserted, first, second]
            .iter()
            .map(|child| {
                let slot = slot(child);
                (slot.y, slot.height)
            })
            .collect()
    }

    let with_transition = run(true);
    let without_transition = run(false);
    assert_eq!(
        with_transition, without_transition,
        "final layout slots are identical with and without the transition"
    );
    assert_eq!(with_transition, vec![(0.0, 20.0), (20.0, 20.0), (40.0, 20.0)]);
}

#[test]
fn reorder_transition_animates_displaced_siblings() {
    let scene = Scene::new();
    let panel = StackPanel::create();
    let reorder = ReorderThemeTransition::create();
    set_object(
        &panel,
        PROP_PANEL_CHILDRENTRANSITIONS,
        &transition_collection(&reorder),
    );
    scene.host(&panel);
    scene.layout();

    let a = red_border(20.0);
    let b = red_border(20.0);
    let c = red_border(20.0);
    append_child(&panel, &a);
    append_child(&panel, &b);
    append_child(&panel, &c);
    scene.layout();
    assert_eq!(slot(&a).y, 0.0);
    assert_eq!(slot(&b).y, 20.0);
    assert_eq!(slot(&c).y, 40.0);

    // Reorder: move `a` after `c` (remove + insert at the end).
    remove_child_at(&panel, 0);
    insert_child(&panel, 2, &a);
    scene.layout();

    // New order: b=0, c=20, a=40. The displaced siblings animate; the reordered item appears.
    assert_eq!(slot(&b).y, 0.0);
    assert_eq!(slot(&c).y, 20.0);
    assert_eq!(slot(&a).y, 40.0);
    assert!(is_transitioning(&b), "the first displaced sibling animates");
    assert!(is_transitioning(&c), "the second displaced sibling animates");
    assert!(!is_transitioning(&a), "the reordered item appears at its new slot");
    assert_eq!(translate(&b), (0.0, 20.0));
    assert_eq!(translate(&c), (0.0, 20.0));

    scene.frame(0);
    scene.frame(50);
    // Stagger: the first sibling has started (0 ms step), the second waits for its 50 ms step.
    let b_translate = translate(&b).1;
    assert!(
        b_translate < 20.0 && b_translate > 0.0,
        "first sibling moved at 50 ms, got {b_translate}"
    );
    assert_eq!(
        translate(&c).1,
        20.0,
        "second sibling waits for its stagger step"
    );

    scene.frame(250);
    assert_eq!(translate(&b), (0.0, 0.0));
    assert_eq!(translate(&c), (0.0, 0.0));
    assert!(!is_transitioning(&b));
    assert!(!is_transitioning(&c));
}

// ---- The transitions move the theme layer, not the properties of the app -------------------

fn app_transform(element: &DependencyObject, x: f64) -> Strong<DependencyObject> {
    let transform = TranslateTransform::create();
    support::set_f64(&transform, PROP_TRANSLATETRANSFORM_X, x);
    set_object(element, PROP_UIELEMENT_RENDERTRANSFORM, &transform);
    transform
}

fn has_transform(element: &DependencyObject, transform: &Strong<DependencyObject>) -> bool {
    matches!(
        element.get_value(PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM)),
        Value::Object(current) if current.ptr_eq(transform)
    )
}

#[test]
fn each_layout_transition_leaves_the_transform_of_the_app_alone() {
    // (the transition, what happens to the element)
    for (name, action) in [
        ("Entrance", "enters"),
        ("AddDelete", "enters"),
        ("AddDelete", "moves"),
        ("AddDelete", "leaves"),
        ("Reposition", "moves"),
        ("Reorder", "moves"),
    ] {
        let what = format!("{name}, the element {action}");
        let scene = Scene::new();
        let panel = StackPanel::create();
        scene.host(&panel);
        let sut = red_border(20.0);
        let of_the_app = app_transform(&sut, 7.0);
        support::set_f64(&sut, PROP_UIELEMENT_OPACITY, 0.8);
        if action != "enters" {
            append_child(&panel, &sut);
            scene.layout();
        }
        let transition =
            activate(&format!("Microsoft.UI.Xaml.Media.Animation.{name}ThemeTransition"))
                .unwrap_or_else(|error| panic!("{name}: {error}"));
        set_object(&panel, PROP_PANEL_CHILDRENTRANSITIONS, &transition_collection(&transition));
        match action {
            "enters" => append_child(&panel, &sut),
            "moves" => insert_child(&panel, 0, &red_border(30.0)),
            _ => remove_child_at(&panel, 0),
        }
        scene.layout();
        assert_eq!(
            is_transitioning(&sut),
            action != "leaves",
            "{what}: the transition runs"
        );
        assert_eq!(TransitionTarget::active_count(), usize::from(action == "leaves"), "{what}");

        scene.frame(0);
        for time in [0, 60, 120] {
            scene.frame(time);
            assert!(has_transform(&sut, &of_the_app), "{what}, {time} ms");
            assert_eq!(f64_property(&of_the_app, PROP_TRANSLATETRANSFORM_X), 7.0);
            assert_eq!(f64_property(&sut, PROP_UIELEMENT_OPACITY), 0.8, "{what}, {time} ms");
            let matrix = UIElement::visual(&sut).transform_matrix();
            let (x, y) = translate(&sut);
            assert_eq!(
                (f64::from(matrix[12]), f64::from(matrix[13])),
                (7.0 + x, f64::from(y as f32)),
                "{what}, {time} ms: both movements add up"
            );
            let shown = f64::from(UIElement::visual(&sut).opacity());
            assert!((shown - 0.8 * opacity(&sut)).abs() < 0.001, "{what}, {time} ms: {shown}");
            if time == 60 {
                if action == "moves" {
                    assert!(y > -30.0 && y < 0.0, "{what}: on its way at {y}");
                } else {
                    assert!(opacity(&sut) > 0.05 && opacity(&sut) < 0.95, "{what}: fading");
                }
            }
        }
        scene.frame(600);
        scene.frame(620);
        assert!(!is_transitioning(&sut), "{what}");
        assert_eq!(TransitionTarget::active_count(), 0, "{what}");
        assert!(has_transform(&sut, &of_the_app), "{what}, afterwards");
        assert_eq!((opacity(&sut), translate(&sut)), (1.0, (0.0, 0.0)), "{what}, afterwards");
        assert_eq!(f64_property(&sut, PROP_UIELEMENT_OPACITY), 0.8, "{what}, afterwards");
    }
}

#[test]
fn a_transform_that_the_app_sets_during_a_transition_stays() {
    let scene = Scene::new();
    let panel = StackPanel::create();
    let entrance = EntranceThemeTransition::create();
    set_object(&panel, PROP_PANEL_CHILDRENTRANSITIONS, &transition_collection(&entrance));
    scene.host(&panel);
    let sut = red_border(20.0);
    app_transform(&sut, 7.0);
    append_child(&panel, &sut);
    scene.layout();
    scene.frame(0);
    scene.frame(100);
    assert!(is_transitioning(&sut));

    let new = app_transform(&sut, 9.0);
    scene.frame(150);
    let way = translate(&sut).1;
    assert!(way > 0.0 && way < 28.0, "the transition goes on, {way}");
    assert_eq!(UIElement::visual(&sut).transform_matrix()[12], 9.0);
    scene.frame(400);
    scene.frame(420);
    assert!(!is_transitioning(&sut));
    assert!(has_transform(&sut, &new));
    assert_eq!(UIElement::visual(&sut).transform_matrix()[12], 9.0);
}

/// Once a delete transition is over the hidden values are cleared and the remaining elements are
/// unaffected.
#[test]
fn a_finished_delete_transition_leaves_the_elements_at_rest() {
    let scene = Scene::new();
    let panel = StackPanel::create();
    let add_delete = AddDeleteThemeTransition::create();
    set_object(
        &panel,
        PROP_PANEL_CHILDRENTRANSITIONS,
        &transition_collection(&add_delete),
    );
    scene.host(&panel);
    scene.layout();

    let keep = red_border(20.0);
    let leaving = red_border(20.0);
    append_child(&panel, &keep);
    append_child(&panel, &leaving);
    scene.layout();
    // Let the AddDelete add animations finish first.
    scene.frame(0);
    scene.frame(200);
    assert_eq!(opacity(&keep), 1.0);
    assert_eq!(opacity(&leaving), 1.0);

    remove_child_at(&panel, 1);
    scene.frame(0);
    scene.frame(50);
    let mid = opacity(&leaving);
    assert!(mid > 0.0 && mid < 1.0, "leaving opacity mid-animation, got {mid}");

    scene.frame(167);
    assert_eq!(TransitionTarget::active_count(), 0);
    assert!(!is_live(&leaving));
    assert_eq!(
        opacity(&leaving),
        1.0,
        "the animated opacity is cleared when the transition ends"
    );
    assert_eq!(opacity(&keep), 1.0, "the remaining element is unaffected");
    assert_eq!(
        slot(&keep),
        RectF {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 20.0
        },
        "the remaining element keeps its layout slot"
    );
}

