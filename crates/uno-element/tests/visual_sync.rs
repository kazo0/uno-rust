//! Visual sync, selective re-record and `ElementCompositionPreview.GetElementVisual` tests
//! (APP-04, REND-01, D-13), including the ported Uno `When_CornerRadius_AntiAliasing`
//! (`Given_Border.cs`), and the incremental sync: how many elements a frame visits, and that every
//! input of a visual reaches it on the next frame.
//!
//! In a debug build each frame also runs `uno-element`'s `sync_check`, which panics on any visual
//! the incremental sync missed; the assertions here also hold in a release build. Asking for an
//! element's visual pins the element (it is synchronised on every frame from then on), so a test
//! asks only after the frame it is about.

mod support;

use uno_base::Strong;
use uno_element::repeater::items_repeater_scroll_host::ItemsRepeaterScrollHost;
use uno_element::scrolling::scroll_viewer::ScrollViewer;
use uno_element::selectors::list_view_item_presenter::ListViewItemPresenter;
use uno_element::{
    AddDeleteThemeTransition, Border, Canvas, CompositeTransform, ContentControl, Control,
    ControlTemplate, ElementCompositionPreview, GradientBrush, GradientStop,
    GradientStopCollection, Grid, LinearGradientBrush,
    Panel, Popup, RectangleGeometry, RenderTargetBitmap, ScaleTransform,
    StackPanel, TemplateContext, TemplateFactory, TextBlock, TransformCollection,
    TransformGroup, TransitionCollection, TransitionTarget, TranslateTransform, UIElement,
    UIElementCollection, composition_target,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::*;
use uno_props::{BaseSource, ClassVTable, DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, CornerRadius, RectF, SizeF, Thickness};

fn thickness(all: f64) -> Thickness {
    Thickness {
        left: all,
        top: all,
        right: all,
        bottom: all,
    }
}

fn solid(argb: u32) -> Strong<DependencyObject> {
    let brush = SolidColorBrush::create();
    let color = Color {
        a: (argb >> 24) as u8,
        r: (argb >> 16) as u8,
        g: (argb >> 8) as u8,
        b: argb as u8,
    };
    brush
        .set_value(
            PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(color)),
        )
        .expect("SolidColorBrush.Color");
    brush
}

fn set_background(border: &DependencyObject, argb: u32) {
    border
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(solid(argb)),
        )
        .expect("Background");
}

fn damage_contains(damage: &[RectF], x: f32, y: f32) -> bool {
    damage
        .iter()
        .any(|rect| x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height)
}

/// A 200x120 Border with background, border, corner radius and padding (border-basic's root).
fn build_root_border() -> Strong<DependencyObject> {
    let border = Border::create();
    set_background(&border, 0xFF2E_7D32);
    border
        .set_value(
            PropertyIndex(PROP_BORDER_BORDERTHICKNESS),
            Value::Struct(StructValue::Thickness(thickness(3.5))),
        )
        .expect("BorderThickness");
    border
        .set_value(
            PropertyIndex(PROP_BORDER_CORNERRADIUS),
            Value::Struct(StructValue::CornerRadius(CornerRadius {
                top_left: 8.0,
                top_right: 4.0,
                bottom_right: 12.0,
                bottom_left: 0.0,
            })),
        )
        .expect("CornerRadius");
    border
        .set_value(
            PropertyIndex(PROP_BORDER_PADDING),
            Value::Struct(StructValue::Thickness(thickness(4.0))),
        )
        .expect("Padding");
    border
}

#[test]
fn no_change_second_frame_records_zero_elements_and_visuals() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 120.0,
        },
        1.0,
    );
    let border = build_root_border();
    root.set_content(&border);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");

    let first = composition_target::frame(&root.content_root(), &factory, 0).expect("first frame");
    assert_eq!(
        root.content_root().recorded_element_count(),
        1,
        "the first frame records the border's content"
    );
    assert_eq!(root.content_root().recorded_visual_count(), 0);
    assert!(!first.damage.is_empty(), "the first frame damages the border");

    let second =
        composition_target::frame(&root.content_root(), &factory, 16_666_667).expect("second frame");
    assert_eq!(
        root.content_root().recorded_element_count(),
        0,
        "an unchanged frame re-records no elements"
    );
    assert_eq!(
        root.content_root().recorded_visual_count(),
        0,
        "an unchanged frame commits no re-recorded visuals"
    );
    assert!(second.damage.is_empty(), "an unchanged frame damages nothing");
}

#[test]
fn background_change_records_exactly_one_element() {
    let root = support::TestRoot::new(
        SizeF {
            width: 200.0,
            height: 120.0,
        },
        1.0,
    );
    let border = build_root_border();
    root.set_content(&border);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    composition_target::frame(&root.content_root(), &factory, 0).expect("first frame");

    set_background(&border, 0xFF1565C0);
    let snapshot = composition_target::frame(&root.content_root(), &factory, 16_666_667)
        .expect("second frame");
    assert_eq!(
        root.content_root().recorded_element_count(),
        1,
        "changing Border.Background re-records exactly the border"
    );
    assert!(!snapshot.damage.is_empty(), "the changed border is damaged");
}

#[test]
fn margin_change_re_records_nothing_and_damages_old_and_new_bounds() {
    let root = support::TestRoot::new(
        SizeF {
            width: 100.0,
            height: 50.0,
        },
        1.0,
    );
    let border = Border::create();
    set_background(&border, 0xFF2E_7D32);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    support::set_enum(&border, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    support::set_enum(&border, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    root.set_content(&border);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    composition_target::frame(&root.content_root(), &factory, 0).expect("first frame");

    support::set_thickness(&border, PROP_FRAMEWORKELEMENT_MARGIN, thickness(10.0));
    let snapshot = composition_target::frame(&root.content_root(), &factory, 16_666_667)
        .expect("second frame");

    let offset = UIElement::layout_offset(&border);
    assert_eq!((offset.x, offset.y), (10.0, 10.0), "the margin moved the border");
    assert_eq!(
        UIElement::render_size(&border),
        SizeF {
            width: 40.0,
            height: 20.0
        },
        "the size is unchanged"
    );
    assert_eq!(
        root.content_root().recorded_element_count(),
        0,
        "moving the border re-records nothing"
    );
    assert!(
        damage_contains(&snapshot.damage, 20.0, 10.0),
        "the vacated bounds are damaged: {:?}",
        snapshot.damage
    );
    assert!(
        damage_contains(&snapshot.damage, 30.0, 20.0),
        "the new bounds are damaged: {:?}",
        snapshot.damage
    );
    assert!(
        !damage_contains(&snapshot.damage, 80.0, 45.0),
        "the damage stays near the moved border: {:?}",
        snapshot.damage
    );
}

#[test]
fn get_element_visual_is_stable_and_tracks_render_size() {
    let root = support::TestRoot::new(
        SizeF {
            width: 100.0,
            height: 50.0,
        },
        1.0,
    );
    let border = Border::create();
    set_background(&border, 0xFF2E_7D32);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    root.set_content(&border);
    root.layout().expect("layout pass");

    let first = ElementCompositionPreview::get_element_visual(&border);
    let second = ElementCompositionPreview::get_element_visual(&border);
    assert!(
        first.same_object(&second),
        "GetElementVisual returns the element's one visual"
    );
    let render_size = UIElement::render_size(&border);
    assert_eq!(
        first.size(),
        [render_size.width, render_size.height],
        "the visual size equals the render size after layout"
    );
    assert_eq!(first.size(), [40.0, 20.0]);
}

/// Ported from Uno `Given_Border.cs` `When_CornerRadius_AntiAliasing`: the rounded red border
/// over the green border must blend at the circle's edge (not pure red/green only). The Grid in
/// the original scene is replaced by a Canvas placing both 60x60 borders at (0, 0) (D-12; Grid
/// is plan 03-15).
#[test]
fn when_corner_radius_anti_aliasing() {
    let root = support::TestRoot::new(
        SizeF {
            width: 60.0,
            height: 60.0,
        },
        1.0,
    );
    let canvas = Canvas::create();
    let background = Border::create();
    set_background(&background, 0xFF008000);
    support::set_f64(&background, PROP_FRAMEWORKELEMENT_WIDTH, 60.0);
    support::set_f64(&background, PROP_FRAMEWORKELEMENT_HEIGHT, 60.0);
    let rounded_corner = Border::create();
    set_background(&rounded_corner, 0xFFFF0000);
    support::set_f64(&rounded_corner, PROP_FRAMEWORKELEMENT_WIDTH, 60.0);
    support::set_f64(&rounded_corner, PROP_FRAMEWORKELEMENT_HEIGHT, 60.0);
    rounded_corner
        .set_value(
            PropertyIndex(PROP_BORDER_CORNERRADIUS),
            Value::Struct(StructValue::CornerRadius(CornerRadius {
                top_left: 30.0,
                top_right: 30.0,
                bottom_right: 30.0,
                bottom_left: 30.0,
            })),
        )
        .expect("CornerRadius");
    support::append_child(&canvas, &background);
    support::append_child(&canvas, &rounded_corner);
    root.set_content(&canvas);

    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    let snapshot = composition_target::frame(&root.content_root(), &factory, 0).expect("frame");
    let mut target = factory.create_software_target(60, 60).expect("software target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let pixels = target.read_pixels();
    assert_eq!(pixels.len(), 60 * 60 * 4);

    let mut edge = 0u32;
    let mut blended = 0u32;
    for y in 0..60u32 {
        for x in 0..60u32 {
            let dx = x as f64 + 0.5 - 30.0;
            let dy = y as f64 + 0.5 - 30.0;
            if ((dx * dx + dy * dy).sqrt() - 30.0).abs() <= 1.5 {
                edge += 1;
                let i = ((y * 60 + x) * 4) as usize;
                let (r, g) = (pixels[i], pixels[i + 1]);
                let is_red = r > 250 && g < 5;
                let is_green = r < 5 && g > 100;
                if !is_red && !is_green {
                    blended += 1;
                }
            }
        }
    }
    assert!(
        blended >= edge / 5,
        "expected anti-aliased (blended) pixels along the rounded edge, found {blended}/{edge}"
    );
}

/// Renders `element` as the root of a `width` x `height` window and returns its RGBA pixels.
fn render_root(element: Strong<DependencyObject>, width: f32, height: f32) -> Vec<u8> {
    let root = support::TestRoot::new(SizeF { width, height }, 1.0);
    root.set_content(&element);
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    let snapshot = composition_target::frame(&root.content_root(), &factory, 0).expect("frame");
    let mut target = factory
        .create_software_target(width as u32, height as u32)
        .expect("software target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    target.read_pixels()
}

fn fixed_border(argb: u32) -> Strong<DependencyObject> {
    let border = Border::create();
    set_background(&border, argb);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    border
}

fn child_border(border_brush: Value, border_thickness: f64) -> Strong<DependencyObject> {
    let parent = fixed_border(0xFF008000);
    let child = fixed_border(0xFFFF0000);
    child
        .set_value(PropertyIndex(PROP_BORDER_BORDERBRUSH), border_brush)
        .expect("BorderBrush");
    child
        .set_value(
            PropertyIndex(PROP_BORDER_BORDERTHICKNESS),
            Value::Struct(StructValue::Thickness(thickness(border_thickness))),
        )
        .expect("BorderThickness");
    Border::set_child(&parent, Some(&child)).expect("Child");
    parent
}

/// Ported from Uno `Given_Border.cs` `When_Non_Empty_Null_Border`: a transparent border brush
/// renders the same as a null one, and both differ from a zero-thickness border.
#[test]
fn when_non_empty_null_border() {
    let transparent = render_root(
        child_border(Value::Object(solid(0x0000_0000)), 4.0),
        40.0,
        40.0,
    );
    let null_brush = render_root(child_border(Value::Null, 4.0), 40.0, 40.0);
    let zero_thickness = render_root(child_border(Value::Null, 0.0), 40.0, 40.0);
    assert_eq!(
        transparent, null_brush,
        "a transparent BorderBrush renders like a null one"
    );
    assert_ne!(
        null_brush, zero_thickness,
        "a zero-thickness border renders differently"
    );
}

// ---- The incremental sync ----------------------------------------------------------------------

struct Scene {
    root: support::TestRoot,
    factory: SkiaDrawingFactory,
    now_ms: std::cell::Cell<u64>,
}

impl Scene {
    fn new(content: &Strong<DependencyObject>) -> Scene {
        let window = SizeF { width: 400.0, height: 400.0 };
        let root = support::TestRoot::new(window, 1.0);
        root.set_content(content);
        let scene = Scene {
            root,
            factory: SkiaDrawingFactory::load_default().expect("load skia"),
            now_ms: std::cell::Cell::new(0),
        };
        scene.frame();
        scene.root.pump();
        scene.frame();
        scene
    }

    fn frame(&self) {
        self.frame_after(16);
    }

    fn frame_after(&self, ms: u64) {
        self.now_ms.set(self.now_ms.get() + ms);
        composition_target::frame(&self.root.content_root(), &self.factory, self.now_ms.get() * 1_000_000)
            .expect("frame");
    }

    /// The pixels of the next frame, 400 wide.
    fn pixels(&self) -> Vec<u8> {
        self.now_ms.set(self.now_ms.get() + 16);
        let now_ns = self.now_ms.get() * 1_000_000;
        let snapshot = composition_target::frame(&self.root.content_root(), &self.factory, now_ns)
            .expect("frame");
        let mut target = self.factory.create_software_target(400, 400).expect("software target");
        uno_composition::frame_snapshot::replay(&snapshot, target.session());
        target.read_pixels()
    }

    /// The elements the last frame visited: `[sync, synchronised, record]`.
    fn counts(&self) -> [u64; 3] {
        let counts = self.root.content_root().visual_sync_counts();
        [counts.sync_visited, counts.synced, counts.record_visited]
    }
}

fn set(object: &DependencyObject, property: u32, value: Value) {
    object.set_value(PropertyIndex(property), value).expect("set_value");
}

/// A `width` x 20 border, which paints.
fn box_of(width: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    set_background(&border, 0xFF33_6699);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
    support::set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
    border
}

fn with_children(
    panel: Strong<DependencyObject>,
    children: &[&Strong<DependencyObject>],
) -> Strong<DependencyObject> {
    for child in children {
        support::append_child(&panel, child);
    }
    panel
}

fn remove_child(panel: &Strong<DependencyObject>, index: u32) {
    let children = Panel::children(panel).expect("children");
    UIElementCollection::remove_at(&children, index).expect("remove");
}

/// The linear part of the visual's transform matrix and its translation.
fn matrix(element: &DependencyObject) -> [f32; 6] {
    let m = UIElement::visual(element).transform_matrix();
    [m[0], m[1], m[4], m[5], m[12], m[13]]
}

const MIRRORED_40: [f32; 6] = [-1.0, 0.0, 0.0, 1.0, 40.0, 0.0];
const IDENTITY: [f32; 6] = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn shows(parent: &DependencyObject, children: &[&Strong<DependencyObject>]) -> bool {
    let shown = uno_composition::ContainerVisual::try_from_object(
        &UIElement::visual(parent).composition_object(),
    )
    .expect("container visual")
    .children()
    .to_vec();
    shown.len() == children.len()
        && shown.iter().zip(children).all(|(a, b)| a.same_object(&UIElement::visual(b)))
}

fn text(value: &str) -> Strong<DependencyObject> {
    let block = TextBlock::create();
    TextBlock::set_text(&block, Value::Str(value.into())).expect("Text");
    block
}

fn templated(factory: fn(&mut TemplateContext) -> Strong<DependencyObject>) -> Strong<DependencyObject> {
    let control = ContentControl::create();
    let template =
        ControlTemplate::create_for_target(TypeIndex(TYPE_CONTENTCONTROL), TemplateFactory::new(factory));
    Control::set_template(&control, Some(&template)).expect("Template");
    control
}

#[test]
fn an_unchanged_frame_visits_no_element() {
    support::install_committed_fonts();
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&box_of(30.0))).expect("Child");
    let control = templated(|_| with_children(Grid::create(), &[&box_of(10.0), &text("part")]));
    let inner = with_children(StackPanel::create(), &[&box_of(50.0), &text("hello"), &control]);
    let content = with_children(Grid::create(), &[&inner, &with_children(Canvas::create(), &[&box_of(5.0)]), &popup]);
    let scene = Scene::new(&content);
    assert_eq!(scene.counts(), [0, 0, 0]);

    // Opened and closed again: the popup layer now exists and stays empty.
    Popup::set_is_open(&popup, true).expect("open");
    scene.frame();
    Popup::set_is_open(&popup, false).expect("close");
    scene.frame();
    scene.root.pump();
    scene.frame();
    scene.frame();
    assert_eq!(scene.counts(), [0, 0, 0]);
}

#[test]
fn a_moved_element_visits_only_its_path() {
    let target = box_of(10.0);
    let content = Grid::create();
    for column in 0..10 {
        let canvas = Canvas::create();
        for _ in 0..25 {
            support::append_child(&canvas, &box_of(8.0));
        }
        if column == 4 {
            support::append_child(&canvas, &target);
        }
        support::append_child(&content, &canvas);
    }
    let scene = Scene::new(&content);
    assert_eq!(scene.counts(), [0, 0, 0]);

    set(&target, PROP_CANVAS_LEFT, Value::F64(33.0));
    scene.frame();
    let [visited, synced, recorded] = scene.counts();
    assert!(visited <= 3, "the grid, one canvas and the box, not {visited}");
    assert!(synced <= 2, "the canvas that arranged and the box, not {synced}");
    assert_eq!(recorded, 0);
    assert_eq!(UIElement::visual(&target).arrange_offset(), [33.0, 0.0, 0.0]);

    set_background(&target, 0xFF00_0000);
    scene.frame();
    assert_eq!(scene.counts()[2], 3, "the record walk follows the same path");
    assert_eq!(scene.root.content_root().recorded_element_count(), 1);
}

#[test]
fn a_nested_transform_reaches_the_visual() {
    let inner = TranslateTransform::create();
    let group = |child: &Strong<DependencyObject>| {
        let group = TransformGroup::create();
        let children = TransformGroup::children(&group).expect("Children");
        TransformCollection::append(&children, Value::Object(child.clone())).expect("append");
        group
    };
    let target = box_of(10.0);
    set(&target, PROP_UIELEMENT_RENDERTRANSFORM, Value::Object(group(&group(&inner))));
    let scene = Scene::new(&with_children(Canvas::create(), &[&target]));
    TranslateTransform::set_x(&inner, 12.0).expect("X");
    scene.frame();
    assert_eq!(matrix(&target), [1.0, 0.0, 0.0, 1.0, 12.0, 0.0]);
}

#[test]
fn a_change_inside_a_clip_geometry_reaches_the_pixels() {
    let geometry = RectangleGeometry::create();
    let set_clip = |width: f64| {
        let rect = uno_types::Rect { x: 0.0, y: 0.0, width, height: 20.0 };
        RectangleGeometry::set_rect(&geometry, rect).expect("Rect");
    };
    set_clip(10.0);
    let target = box_of(40.0);
    set(&target, PROP_UIELEMENT_CLIP, Value::Object(geometry.clone()));
    let content = with_children(Canvas::create(), &[&target]);
    let scene = Scene::new(&content);
    let is_painted = |x: usize| {
        let mut bitmap = RenderTargetBitmap::new(&scene.factory);
        let _ = bitmap.render_to_size_async(&target, 40, 20).expect("render");
        scene.root.pump();
        let pixels = bitmap.get_pixels_async().expect("pixels");
        scene.root.pump();
        pixels.get_results().expect("pixels")[(5 * 40 + x) * 4 + 3] != 0
    };
    assert_eq!([5, 15, 35].map(is_painted), [true, false, false]);

    set_clip(20.0);
    scene.frame();
    assert_eq!([5, 15, 35].map(is_painted), [true, true, false], "Rect");

    let transform = TranslateTransform::create();
    set(&geometry, PROP_GEOMETRY_TRANSFORM, Value::Object(transform.clone()));
    TranslateTransform::set_x(&transform, 10.0).expect("X");
    scene.frame();
    assert_eq!([5, 15, 25].map(is_painted), [false, true, true], "Transform");
}

#[test]
fn a_gradient_stop_records_its_owner_only() {
    let brush = LinearGradientBrush::create();
    let stops = GradientBrush::gradient_stops(&brush).expect("stops");
    let stop = GradientStop::with(0.0, Color { a: 255, r: 255, g: 0, b: 0 });
    GradientStopCollection::append(&stops, Value::Object(stop.clone())).expect("append");
    let target = box_of(40.0);
    set(&target, PROP_BORDER_BACKGROUND, Value::Object(brush));
    let scene = Scene::new(&with_children(Canvas::create(), &[&box_of(5.0), &target]));
    GradientStop::set_color(&stop, Color { a: 255, r: 0, g: 0, b: 255 }).expect("Color");
    scene.frame();
    assert_eq!(scene.root.content_root().recorded_element_count(), 1);
    assert_eq!(scene.counts(), [2, 1, 2]);
}

#[test]
fn a_z_index_reorders_the_visuals() {
    let (first, second) = (box_of(10.0), box_of(20.0));
    let panel = with_children(Canvas::create(), &[&first, &second]);
    let scene = Scene::new(&panel);
    set(&first, PROP_CANVAS_ZINDEX, Value::I32(1));
    scene.frame();
    assert!(shows(&panel, &[&second, &first]));
}

#[test]
fn opacity_from_every_source_reaches_the_visual() {
    // One element per source: reading a visual pins its element.
    let targets: Vec<_> = (0..3).map(|_| box_of(10.0)).collect();
    let scene = Scene::new(&with_children(StackPanel::create(), &targets.iter().collect::<Vec<_>>()));
    let opacity = |target: &Strong<DependencyObject>| UIElement::visual(target).opacity();
    let property = PropertyIndex(PROP_UIELEMENT_OPACITY);

    targets[0]
        .set_value_with_source(property, Value::F64(0.25), BaseSource::Style)
        .expect("style value");
    let animation = uno_anim::DoubleAnimation::create();
    set(&animation, PROP_DOUBLEANIMATION_TO, Value::F64(0.5));
    let storyboard = uno_anim::Storyboard::create();
    uno_anim::Storyboard::add_child(&storyboard, &animation).expect("child");
    uno_anim::Storyboard::set_target(&animation, &targets[1]).expect("target");
    uno_anim::Storyboard::set_target_property(&animation, "Opacity").expect("property");
    uno_anim::Storyboard::begin(&storyboard).expect("begin");
    set(&targets[2], PROP_UIELEMENT_OPACITY, Value::F64(0.75));
    scene.frame();
    scene.frame_after(500);
    scene.frame_after(1000);
    assert_eq!(opacity(&targets[0]), 0.25);
    assert_eq!(opacity(&targets[1]), 0.5);
    targets[2].clear_value(property).expect("clear");
    scene.frame();
    assert_eq!(opacity(&targets[2]), 1.0);
}

#[test]
fn a_flow_direction_flip_reaches_every_dependent_child() {
    support::install_committed_fonts();
    let inheriting = box_of(40.0);
    let local = box_of(40.0);
    support::set_enum(&local, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, 0);
    let block = text("deep");
    support::set_f64(&block, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    let deep = with_children(Grid::create(), &[&with_children(Grid::create(), &[&block])]);
    let flipped = with_children(StackPanel::create(), &[&inheriting, &local, &deep]);
    let scene = Scene::new(&with_children(Grid::create(), &[&flipped]));

    support::set_enum(&flipped, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, 1);
    scene.frame();
    assert_eq!(matrix(&flipped)[0], -1.0);
    assert_eq!(matrix(&inheriting), IDENTITY, "the same direction as its parent");
    assert_eq!(matrix(&local), MIRRORED_40, "its parent's direction changed under it");
    assert_eq!(matrix(&block), MIRRORED_40, "text cancels the mirror above it");
}

#[test]
fn a_layout_clip_follows_a_flow_direction_flip() {
    // Wider than its slot, so it is clipped, on the side the direction says.
    let clipped = box_of(60.0);
    support::set_enum(&clipped, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, 0);
    support::set_enum(&clipped, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    let slot = with_children(Grid::create(), &[&clipped]);
    support::set_f64(&slot, PROP_FRAMEWORKELEMENT_WIDTH, 25.0);
    let scene = Scene::new(&slot);
    support::set_enum(&slot, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, 1);
    scene.frame();
    let clip = UIElement::visual(&clipped).layout_clip().expect("a layout clip");
    assert_eq!(clip.rect.x, 35.0);
    assert_eq!(clip.rect.width, 25.0);
}

#[test]
fn an_unvisited_descendant_follows_the_width_of_a_mirrored_ancestor() {
    support::install_committed_fonts();
    // Canvases, so a wider ancestor changes neither the size nor the offset of what is inside.
    let part = box_of(40.0);
    support::set_f64(&part, PROP_CANVAS_LEFT, 10.0);
    let inner = with_children(Canvas::create(), &[&part, &text("deep")]);
    let mirrored = with_children(Canvas::create(), &[&inner]);
    support::set_f64(&mirrored, PROP_FRAMEWORKELEMENT_WIDTH, 200.0);
    support::set_f64(&mirrored, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    support::set_enum(&mirrored, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, 1);
    let scene = Scene::new(&with_children(Canvas::create(), &[&mirrored]));
    // The painted columns of the box, on a row that crosses it.
    let blue = |pixels: &[u8]| {
        let row = &pixels[18 * 400 * 4..19 * 400 * 4];
        let columns: Vec<usize> =
            (0..400).filter(|x| row[x * 4..x * 4 + 4] == [0x33, 0x66, 0x99, 0xFF]).collect();
        (columns.first().copied(), columns.last().copied())
    };
    assert_eq!(blue(&scene.pixels()), (Some(150), Some(189)));

    support::set_f64(&mirrored, PROP_FRAMEWORKELEMENT_WIDTH, 300.0);
    let pixels = scene.pixels();
    assert_eq!(scene.counts()[1], 2, "the ancestor and the parent that arranges it, nothing inside");
    assert_eq!(blue(&pixels), (Some(250), Some(289)));
}

/// Two nested direction layers over boxes and text; `None` inherits.
#[derive(Clone, Copy)]
struct Layers {
    outer: Option<i64>,
    outer_width: f64,
    middle: Option<i64>,
    middle_width: f64,
}

/// The outer and the middle layer of `layers`, below a root that has neither.
fn layered(layers: Layers) -> (Scene, Strong<DependencyObject>, Strong<DependencyObject>) {
    let directed = |element: Strong<DependencyObject>, direction: i64| {
        support::set_enum(&element, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, direction);
        element
    };
    let at = |element: Strong<DependencyObject>, top: f64| {
        support::set_f64(&element, PROP_CANVAS_LEFT, 7.0);
        support::set_f64(&element, PROP_CANVAS_TOP, top);
        element
    };
    // A mark at the left end, so a missed mirror shows.
    let lopsided = |width: f64| {
        let mark = Border::create();
        set_background(&mark, 0xFFCC_3300);
        support::set_f64(&mark, PROP_FRAMEWORKELEMENT_WIDTH, 5.0);
        support::set_enum(&mark, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
        let element = with_children(Grid::create(), &[&box_of(width), &mark]);
        support::set_f64(&element, PROP_FRAMEWORKELEMENT_WIDTH, width);
        support::set_f64(&element, PROP_FRAMEWORKELEMENT_HEIGHT, 20.0);
        element
    };
    // Wider than its slot, so it has a layout clip.
    let clipped = with_children(Grid::create(), &[&directed(lopsided(60.0), 0)]);
    support::set_f64(&clipped, PROP_FRAMEWORKELEMENT_WIDTH, 25.0);
    // An inheriting layer between the directions, so none of these is a child of a layer that changes.
    let inner = with_children(
        Canvas::create(),
        &[
            &at(lopsided(40.0), 0.0),
            &at(directed(lopsided(40.0), 0), 190.0),
            &at(directed(lopsided(40.0), 1), 220.0),
            &at(with_children(directed(StackPanel::create(), 0), &[&lopsided(20.0), &text("left")]), 30.0),
            &at(with_children(directed(StackPanel::create(), 1), &[&lopsided(30.0), &text("right")]), 80.0),
            &at(clipped, 130.0),
            &at(text("deep"), 160.0),
        ],
    );
    let middle = with_children(Canvas::create(), &[&with_children(Grid::create(), &[&inner])]);
    support::set_f64(&middle, PROP_CANVAS_LEFT, 13.0);
    let outer = with_children(Canvas::create(), &[&with_children(Canvas::create(), &[&middle])]);
    // Before the first frame: a new tree owes nothing to change tracking.
    apply(layers, &outer, &middle);
    (Scene::new(&with_children(Canvas::create(), &[&outer])), outer, middle)
}

fn apply(layers: Layers, outer: &DependencyObject, middle: &DependencyObject) {
    for (element, direction, width) in
        [(outer, layers.outer, layers.outer_width), (middle, layers.middle, layers.middle_width)]
    {
        let property = PropertyIndex(PROP_FRAMEWORKELEMENT_FLOWDIRECTION);
        match direction {
            Some(direction) => support::set_enum(element, property.0, direction),
            None => element.clear_value(property).expect("clear"),
        }
        support::set_f64(element, PROP_FRAMEWORKELEMENT_WIDTH, width);
    }
}

#[test]
fn a_changed_right_to_left_tree_draws_like_a_new_one() {
    support::install_committed_fonts();
    let start = Layers { outer: None, outer_width: 300.0, middle: None, middle_width: 200.0 };
    let steps = [
        ("the outer layer turns right-to-left", Layers { outer: Some(1), ..start }),
        ("the outer layer gets wider", Layers { outer: Some(1), outer_width: 380.0, ..start }),
        ("the middle layer turns back", Layers { outer: Some(1), middle: Some(0), ..start }),
        (
            "the middle layer gets narrower",
            Layers { outer: Some(1), middle: Some(0), middle_width: 150.0, ..start },
        ),
        ("only the middle layer is right-to-left", Layers { middle: Some(1), ..start }),
        ("no layer is", start),
    ];
    let (scene, outer, middle) = layered(start);
    let mut previous = scene.pixels();
    for (step, layers) in steps {
        apply(layers, &outer, &middle);
        let changed = scene.pixels();
        assert!(changed != previous, "{step}: the step changes the picture");
        assert!(changed == layered(layers).0.pixels(), "{step}: drawn like a new tree");
        previous = changed;
    }
}

#[test]
fn an_ancestor_scale_flips_text_and_a_translation_does_not_visit_it() {
    support::install_committed_fonts();
    let block = text("deep");
    support::set_f64(&block, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    let ancestor = with_children(Grid::create(), &[&with_children(Grid::create(), &[&block])]);
    let transform = CompositeTransform::create();
    set(&ancestor, PROP_UIELEMENT_RENDERTRANSFORM, Value::Object(transform.clone()));
    let scene = Scene::new(&with_children(Grid::create(), &[&ancestor]));

    CompositeTransform::set_translate_x(&transform, 9.0).expect("TranslateX");
    scene.frame();
    assert_eq!(scene.counts(), [2, 1, 0], "the root and the transformed element");
    CompositeTransform::set_scale_x(&transform, -1.0).expect("ScaleX");
    scene.frame();
    assert_eq!(matrix(&block), MIRRORED_40);
    CompositeTransform::set_scale_x(&transform, 1.0).expect("ScaleX");
    scene.frame();
    assert_eq!(matrix(&block), IDENTITY);
}

#[test]
fn a_reparented_element_moves_between_the_visuals() {
    support::install_committed_fonts();
    let block = text("up");
    support::set_f64(&block, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    let moved = with_children(StackPanel::create(), &[&block]);
    let (from, to) = (with_children(Grid::create(), &[&moved]), Grid::create());
    let scale = ScaleTransform::create();
    ScaleTransform::set_scale_x(&scale, -1.0).expect("ScaleX");
    set(&to, PROP_UIELEMENT_RENDERTRANSFORM, Value::Object(scale));
    let scene = Scene::new(&with_children(StackPanel::create(), &[&from, &to]));

    remove_child(&from, 0);
    support::append_child(&to, &moved);
    scene.frame();
    assert!(shows(&from, &[]));
    assert!(shows(&to, &[&moved]));
    assert_eq!(matrix(&block), MIRRORED_40, "the new ancestor is flipped");
}

#[test]
fn an_open_popup_follows_its_child_and_a_closed_one_catches_up() {
    support::install_committed_fonts();
    let part = box_of(10.0);
    let block = text("in the popup");
    let child = with_children(StackPanel::create(), &[&part, &block]);
    let nested_child = box_of(12.0);
    let nested = Popup::create();
    Popup::set_child(&nested, Some(&nested_child)).expect("Child");
    support::append_child(&child, &nested);
    let popup = Popup::create();
    Popup::set_child(&popup, Some(&child)).expect("Child");
    let content = with_children(Grid::create(), &[&popup]);
    let scene = Scene::new(&content);
    let opacity = |element: &DependencyObject, value| set(element, PROP_UIELEMENT_OPACITY, Value::F64(value));
    let recorded = || scene.root.content_root().recorded_element_count();

    Popup::set_is_open(&popup, true).expect("open");
    scene.frame();
    assert_eq!(recorded(), 3, "the panel, the box and the text of the popup");
    scene.frame();
    assert_eq!(recorded(), 0);
    set_background(&part, 0xFF11_1111);
    scene.frame();
    assert_eq!(recorded(), 1, "a change inside the open popup");

    Popup::set_is_open(&nested, true).expect("open nested");
    scene.frame();
    assert_eq!(recorded(), 1, "the nested popup's box");
    set_background(&nested_child, 0xFF22_2222);
    scene.frame();
    assert_eq!(recorded(), 1, "a change inside the nested popup");

    Popup::set_is_open(&popup, false).expect("close");
    scene.frame();
    opacity(&part, 0.5);
    support::set_enum(&content, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, 1);
    scene.frame();
    Popup::set_is_open(&popup, true).expect("reopen");
    scene.frame();
    assert_eq!(UIElement::visual(&part).opacity(), 0.5);
    support::set_enum(&content, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, 0);
    scene.frame();

    // The child replaced while open.
    let other = box_of(14.0);
    Popup::set_child(&popup, Some(&other)).expect("Child");
    scene.frame();
    assert_eq!(UIElement::visual(&other).size(), [14.0, 20.0]);
}

#[test]
fn a_leaving_element_animates_out_and_goes_away() {
    let child = box_of(20.0);
    let panel = StackPanel::create();
    let transitions = TransitionCollection::create();
    TransitionCollection::add(&transitions, &AddDeleteThemeTransition::create()).expect("add");
    set(&panel, PROP_PANEL_CHILDRENTRANSITIONS, Value::Object(transitions));
    support::append_child(&panel, &child);
    let content = with_children(Grid::create(), &[&panel]);
    let scene = Scene::new(&content);
    for _ in 0..4 {
        scene.frame_after(500);
    }

    remove_child(&panel, 0);
    assert_eq!(TransitionTarget::active_count(), 1);
    scene.frame();
    scene.frame_after(50);
    assert!(shows(&panel, &[]), "the leaving element is shown above the tree");
    let fading = UIElement::visual(&child).opacity();
    assert!(fading > 0.0 && fading < 1.0, "fading out, got {fading}");
    scene.frame_after(2000);
    scene.frame();
    assert_eq!(TransitionTarget::active_count(), 0);

    support::append_child(&panel, &child);
    for _ in 0..4 {
        scene.frame_after(500);
    }
    assert!(shows(&panel, &[&child]));
    assert_eq!(UIElement::visual(&child).opacity(), 1.0);
}

#[test]
fn a_sibling_that_layout_moves_reaches_the_visual() {
    let (first, second) = (box_of(10.0), box_of(10.0));
    let scene = Scene::new(&with_children(StackPanel::create(), &[&first, &second]));
    support::set_f64(&first, PROP_FRAMEWORKELEMENT_HEIGHT, 35.0);
    scene.frame();
    assert_eq!(UIElement::visual(&second).arrange_offset()[1], 35.0);
}

#[test]
fn a_grid_view_item_selection_adds_and_removes_the_border_visual() {
    use uno_element::selectors::grid_view_item::GridViewItem;
    use uno_element::selectors::selector_item::SelectorItem;
    let template = ControlTemplate::create_for_target(
        TypeIndex(TYPE_GRIDVIEWITEM),
        TemplateFactory::new(|_| ListViewItemPresenter::create()),
    );
    // One item per step: reading a visual pins its element.
    let items: Vec<_> = (0..3)
        .map(|_| {
            let item = GridViewItem::create();
            Control::set_template(&item, Some(&template)).expect("Template");
            support::set_f64(&item, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
            support::set_f64(&item, PROP_FRAMEWORKELEMENT_HEIGHT, 30.0);
            item
        })
        .collect();
    let scene = Scene::new(&with_children(StackPanel::create(), &items.iter().collect::<Vec<_>>()));
    let border_sizes = |item: &DependencyObject| {
        let presenter = Control::template_root(item).expect("template root");
        uno_composition::ContainerVisual::try_from_object(
            &UIElement::visual(&presenter).composition_object(),
        )
        .expect("container visual")
        .children()
        .to_vec()
        .iter()
        .map(|visual| visual.size())
        .collect::<Vec<_>>()
    };

    for item in &items {
        SelectorItem::set_is_selected(item, true).expect("select");
    }
    scene.frame();
    assert_eq!(border_sizes(&items[0]), [[40.0, 30.0]]);
    support::set_f64(&items[1], PROP_FRAMEWORKELEMENT_WIDTH, 50.0);
    SelectorItem::set_is_selected(&items[2], false).expect("deselect");
    scene.frame();
    assert_eq!(border_sizes(&items[1]), [[50.0, 30.0]]);
    assert!(border_sizes(&items[2]).is_empty());
}

#[test]
fn a_rasterization_scale_change_reaches_the_corner_clip() {
    let panel = StackPanel::create();
    support::set_f64(&panel, PROP_FRAMEWORKELEMENT_WIDTH, 60.0);
    support::set_f64(&panel, PROP_FRAMEWORKELEMENT_HEIGHT, 60.0);
    let corner = CornerRadius { top_left: 6.0, top_right: 6.0, bottom_right: 6.0, bottom_left: 6.0 };
    set(&panel, PROP_STACKPANEL_CORNERRADIUS, Value::Struct(StructValue::CornerRadius(corner)));
    support::set_thickness(&panel, PROP_STACKPANEL_BORDERTHICKNESS, thickness(1.3));
    let scene = Scene::new(&with_children(Canvas::create(), &[&panel]));
    scene.root.content_root().set_rasterization_scale(2.0);
    scene.frame();
    let clip = UIElement::visual(&panel).children_clip().expect("corner clip");
    let clip = uno_composition::RectangleClip::try_from_object(&clip.composition_object())
        .expect("rectangle clip");
    assert_eq!(clip.left(), 1.5, "1.3 rounds to 1.5 at scale 2");
}

#[test]
fn an_exposed_visual_is_reset_by_the_next_frame() {
    let target = box_of(10.0);
    let scene = Scene::new(&with_children(Canvas::create(), &[&target]));
    let visual = ElementCompositionPreview::get_element_visual(&target);
    scene.frame();
    for _ in 0..3 {
        visual.set_opacity(0.125);
        scene.frame();
        assert_eq!(visual.opacity(), 1.0);
    }
}

#[test]
fn a_child_whose_parent_is_another_object_is_still_reached() {
    let viewer = ScrollViewer::create();
    let template =
        ControlTemplate::create_for_target(TypeIndex(TYPE_SCROLLVIEWER), TemplateFactory::new(|_| box_of(10.0)));
    Control::set_template(&viewer, Some(&template)).expect("Template");
    let host = ItemsRepeaterScrollHost::create();
    ItemsRepeaterScrollHost::set_scroll_viewer(&host, Some(&viewer)).expect("ScrollViewer");
    let scene = Scene::new(&with_children(Grid::create(), &[&host]));
    let part = Control::template_root(&viewer).expect("template root");
    set_background(&part, 0xFF44_4444);
    set(&part, PROP_UIELEMENT_OPACITY, Value::F64(0.5));
    scene.frame();
    assert_eq!(scene.root.content_root().recorded_element_count(), 1);
    assert_eq!(UIElement::visual(&part).opacity(), 0.5);
}

#[test]
fn a_sync_without_a_record_pass_leaves_the_content_for_the_next_frame() {
    let target = box_of(10.0);
    let scene = Scene::new(&with_children(Canvas::create(), &[&target]));
    set_background(&target, 0xFF55_5555);
    composition_target::prepare_frame(&scene.root.content_root(), 1_000_000_000).expect("prepare");
    composition_target::prepare_frame(&scene.root.content_root(), 1_100_000_000).expect("prepare");
    scene.frame_after(2000);
    assert_eq!(scene.root.content_root().recorded_element_count(), 1);
}

#[test]
fn a_snapshot_of_an_inner_element_does_not_spend_its_ancestors_marks() {
    support::install_committed_fonts();
    let block = text("in");
    support::set_f64(&block, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    let sibling = text("by");
    support::set_f64(&sibling, PROP_FRAMEWORKELEMENT_WIDTH, 40.0);
    let inner = with_children(Grid::create(), &[&block]);
    let ancestor = with_children(StackPanel::create(), &[&inner, &sibling]);
    let scale = ScaleTransform::create();
    set(&ancestor, PROP_UIELEMENT_RENDERTRANSFORM, Value::Object(scale.clone()));
    let scene = Scene::new(&with_children(Grid::create(), &[&ancestor]));

    ScaleTransform::set_scale_x(&scale, -1.0).expect("ScaleX");
    let mut bitmap = RenderTargetBitmap::new(&scene.factory);
    let _ = bitmap.render_to_size_async(&inner, 40, 20).expect("render");
    assert_eq!(matrix(&block), MIRRORED_40, "the snapshot sees the flipped ancestor");
    scene.frame();
    assert_eq!(matrix(&sibling), MIRRORED_40, "and the frame still visits the rest");
    assert_eq!(matrix(&block), MIRRORED_40);
}

#[test]
fn an_element_invalidated_by_an_earlier_record_hook_is_recorded_in_the_same_frame() {
    thread_local! {
        static LATER: std::cell::RefCell<Option<Strong<DependencyObject>>> =
            const { std::cell::RefCell::new(None) };
    }
    static RECORDER: ClassVTable = ClassVTable {
        type_index: TypeIndex(TYPE_BORDER),
        base: Some(Border::class_vtable()),
        record: Some(|_, _, _| {
            if let Some(later) = LATER.with(|later| later.borrow_mut().take()) {
                UIElement::invalidate_render(&later);
            }
        }),
        ..ClassVTable::EMPTY
    };
    let first = DependencyObject::new(&RECORDER);
    support::set_f64(&first, PROP_FRAMEWORKELEMENT_WIDTH, 10.0);
    support::set_f64(&first, PROP_FRAMEWORKELEMENT_HEIGHT, 10.0);
    let later = box_of(10.0);
    let content = with_children(StackPanel::create(), &[&first, &with_children(Grid::create(), &[&later])]);
    let scene = Scene::new(&content);
    LATER.with(|slot| *slot.borrow_mut() = Some(later));
    UIElement::invalidate_render(&first);
    scene.frame();
    assert_eq!(scene.root.content_root().recorded_element_count(), 2);
}
