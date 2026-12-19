//! Panel-family layout clipping, z-order, border painting and composition-viewbox tests
//! (CTRL-01, plan 07-20): WinUI's layout clip on the element visual, RTL-mirrored clips, Canvas
//! z-order in composition, Grid re-entrant child add, Panel border paint, the nine-grid brush
//! child visual, the ShapeVisual viewbox and the rotated system focus visual.
//!
//! Tests:
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_ContainerVisual.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_ShapeVisual.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Given_FlowDirection.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Canvas_Measurement.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_SolidColorBrush_UITest.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Media/Given_XamlCompositionBrushBase.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Grid.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Uno/UI/Xaml/Controls/Given_SystemFocusVisual.cs

mod support;

use uno_base::Strong;
use uno_composition::{Compositor, LayoutClip, SnapshotItem};
use uno_element::{
    Border, Grid, Panel, UIElement, UIElementCollection, composition_target,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_PANEL_BACKGROUND, PROP_SOLIDCOLORBRUSH_COLOR,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, RectF, SizeF};

const RED: u32 = 0xFFFF_0000;
const WHITE: u32 = 0xFFFF_FFFF;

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
            PropertyIndex(PROP_SOLIDCOLORBRUSH_COLOR),
            Value::Struct(StructValue::Color(color(argb))),
        )
        .expect("SolidColorBrush.Color");
    brush
}

fn set(element: &DependencyObject, property: u32, value: Value) {
    element.set_value(PropertyIndex(property), value).expect("property");
}

fn append(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append child");
}

fn new_root(width: f32, height: f32, scale: f32) -> (support::TestRoot, SkiaDrawingFactory) {
    support::install_committed_fonts();
    let root = support::TestRoot::new(SizeF { width, height }, scale);
    (root, SkiaDrawingFactory::load_default().expect("load skia"))
}

/// Lays out and renders the root frame into RGBA pixels.
fn render(root: &support::TestRoot, factory: &SkiaDrawingFactory, width: u32, height: u32) -> Vec<u8> {
    root.pump();
    let snapshot = composition_target::frame(&root.content_root(), factory, 0).expect("frame");
    let mut target = factory.create_software_target(width, height).expect("software target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    target.read_pixels()
}

fn pixel(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * width + x) * 4) as usize;
    [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
}

fn is_color(actual: [u8; 4], argb: u32, tolerance: i32) -> bool {
    let c = color(argb);
    let expected = [c.r, c.g, c.b, c.a];
    actual
        .iter()
        .zip(expected)
        .all(|(a, e)| (i32::from(*a) - i32::from(e)).abs() <= tolerance)
}

// --- Task 1: layout clip on the element visual ------------------------------------------------

/// Uno `Given_ContainerVisual.RenderRootVisual_NullParentAncestorClip_DoesNotThrow` (issue
/// #22416): rendering a parentless visual carrying an ancestor layout clip must not throw.
#[test]
fn render_root_visual_null_parent_ancestor_clip_does_not_throw() {
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    let compositor = Compositor::new();
    let visual = compositor.create_container_visual();
    visual.set_size(100.0, 100.0);
    visual.set_offset(30.0, 20.0, 0.0);
    visual.set_layout_clip(Some(LayoutClip {
        rect: RectF {
            x: 30.0,
            y: 20.0,
            width: 50.0,
            height: 40.0,
        },
        is_ancestor_clip: true,
    }));
    assert!(visual.parent().is_none(), "the visual has no parent");

    let snapshot = compositor.commit(visual.as_visual(), &factory, (100, 100), 1.0);
    let mut target = factory.create_software_target(100, 100).expect("target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    assert!(
        snapshot.items.iter().any(|item| matches!(
            item,
            SnapshotItem::Push {
                clip: Some(_),
                ..
            }
        )),
        "the ancestor layout clip is pushed into the frame snapshot"
    );
}

/// WinUI `CFrameworkElement::UpdateLayoutClip`: a child arranged larger than its slot is clipped
/// to the slot on its visual, so its overflow does not paint.
#[test]
fn layout_clip_is_written_to_the_element_visual_and_clips_overflow() {
    let (root, factory) = new_root(200.0, 40.0, 1.0);
    let host = Grid::create();
    set(&host, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(100.0));
    set(&host, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(40.0));
    set(&host, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&host, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
    set(&host, PROP_PANEL_BACKGROUND, Value::Object(solid(WHITE)));

    let child = Border::create();
    set(&child, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(140.0));
    set(&child, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(40.0));
    set(&child, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&child, PROP_BORDER_BACKGROUND, Value::Object(solid(RED)));
    append(&host, &child);
    root.set_content(&host);

    let pixels = render(&root, &factory, 200, 40);
    assert!(
        is_color(pixel(&pixels, 200, 50, 20), RED, 5),
        "inside the slot the child paints red: {:?}",
        pixel(&pixels, 200, 50, 20)
    );
    assert!(
        !is_color(pixel(&pixels, 200, 120, 20), RED, 5),
        "the overflow past the 100px slot is clipped: {:?}",
        pixel(&pixels, 200, 120, 20)
    );
    let clip = UIElement::visual(&child)
        .layout_clip()
        .expect("the oversized child carries a layout clip");
    assert_eq!(
        clip,
        LayoutClip {
            rect: RectF {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 40.0,
            },
            is_ancestor_clip: false,
        }
    );
}
