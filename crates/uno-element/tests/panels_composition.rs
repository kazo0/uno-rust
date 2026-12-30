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

use std::cell::RefCell;
use std::collections::HashMap;

use uno_base::Strong;
use uno_composition::{
    Compositor, ContainerVisual, LayoutClip, SnapshotItem,
};
use uno_element::{
    Border, Canvas, ColumnDefinition, ColumnDefinitionCollection, Ellipse, Grid, Panel,
    RenderTargetBitmap, TextBlock, UIElement, UIElementCollection, XamlCompositionBrushBase, composition_target,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::{PropertyIndex, TypeIndex};
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_BORDERBRUSH, PROP_BORDER_BORDERTHICKNESS,
    PROP_BORDER_CORNERRADIUS, PROP_CANVAS_LEFT, PROP_CANVAS_TOP, PROP_CANVAS_ZINDEX,
    PROP_COLUMNDEFINITION_WIDTH, PROP_FRAMEWORKELEMENT_FLOWDIRECTION,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
    PROP_FRAMEWORKELEMENT_MINHEIGHT, PROP_FRAMEWORKELEMENT_MINWIDTH,
    PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT,
    PROP_FRAMEWORKELEMENT_WIDTH, PROP_GRID_BORDERBRUSH, PROP_GRID_BORDERTHICKNESS,
    PROP_GRID_COLUMN, PROP_GRID_CORNERRADIUS, PROP_PANEL_BACKGROUND, PROP_SHAPE_FILL,
    PROP_SHAPE_STROKE, PROP_SHAPE_STROKETHICKNESS, PROP_SOLIDCOLORBRUSH_COLOR,
    PROP_TEXTELEMENT_FOREGROUND, PROP_TEXTBLOCK_FONTSIZE, PROP_UIELEMENT_VISIBILITY,
    TYPE_PANEL, TYPE_XAMLCOMPOSITIONBRUSHBASE,
};
use uno_props::{ClassVTable, DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, GridLength, GridUnitType, RectF, SizeF, Thickness};

const RED: u32 = 0xFFFF_0000;
const LIME: u32 = 0xFF00_FF00;
const GREEN: u32 = 0xFF00_8000;
const BLUE: u32 = 0xFF00_00FF;
const WHITE: u32 = 0xFFFF_FFFF;
const BROWN: u32 = 0xFFA5_2A2A;
const INDIAN_RED: u32 = 0xFFCD_5C5C;
const VIOLET: u32 = 0xFFEE_82EE;
const DARK_GOLDENROD: u32 = 0xFFB8_860B;
const TRANSPARENT: u32 = 0x0000_0000;

const LTR: i64 = 0;
const RTL: i64 = 1;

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

fn address(element: &DependencyObject) -> usize {
    element as *const DependencyObject as usize
}

#[allow(clippy::too_many_arguments)]
fn has_color(
    pixels: &[u8],
    width: u32,
    height: u32,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
    argb: u32,
    tolerance: i32,
) -> bool {
    (y0..y1.min(height))
        .any(|y| (x0..x1.min(width)).any(|x| is_color(pixel(pixels, width, x, y), argb, tolerance)))
}

fn fixed_border(width: f64, height: f64, argb: u32) -> Strong<DependencyObject> {
    let border = Border::create();
    set(&border, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(width));
    set(&border, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(height));
    set(&border, PROP_BORDER_BACKGROUND, Value::Object(solid(argb)));
    border
}

/// Uno `Given_ContainerVisual.When_Panel_Layout_Clip_Under_Flattening_Transform` (issue #25393):
/// a Panel's layout clip stays correct under an ancestor transform that flattens Z (M33 = 0):
/// the flattened and unflattened trees render identically.
#[test]
fn when_panel_layout_clip_under_flattening_transform() {
    fn build_panel() -> (support::TestRoot, Strong<DependencyObject>, Strong<DependencyObject>) {
        let (root, _factory) = new_root(150.0, 100.0, 1.0);
        let outer = Border::create();
        set(&outer, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(150.0));
        set(&outer, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(100.0));
        set(&outer, PROP_BORDER_BACKGROUND, Value::Object(solid(WHITE)));

        let middle = Border::create();
        set(&middle, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(100.0));
        set(&middle, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));

        let grid = Grid::create();
        set(&grid, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(140.0));
        set(&grid, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
        let rectangle = uno_element::Rectangle::create();
        set(
            &rectangle,
            uno_meta::tables::PROP_SHAPE_FILL,
            Value::Object(solid(RED)),
        );
        append(&grid, &rectangle);
        Border::set_child(&middle, Some(&grid)).expect("Child");
        Border::set_child(&outer, Some(&middle)).expect("Child");
        root.set_content(&outer);
        (root, outer, grid)
    }

    let (root_expected, _outer_expected, grid_expected) = build_panel();
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    let expected_pixels = render(&root_expected, &factory, 150, 100);
    let clip = UIElement::visual(&grid_expected)
        .layout_clip()
        .expect("the 140px Grid overflows its 100px slot");
    assert_eq!(clip.rect.width, 100.0, "the Grid's layout clip is the 100px slot");
    assert!(
        has_color(&expected_pixels, 150, 100, 0, 0, 100, 100, RED, 10),
        "the red child paints inside the clip"
    );
    assert!(
        !has_color(&expected_pixels, 150, 100, 101, 0, 150, 100, RED, 10),
        "the overflow past the clip does not paint"
    );

    let (root_flattened, outer_flattened, _grid) = build_panel();
    let factory = SkiaDrawingFactory::load_default().expect("load skia");
    // Lay out and record the tree's content, then flatten the outer visual's transform and
    // commit again.
    let _ = render(&root_flattened, &factory, 150, 100);
    // `Projection = Matrix3DProjection(1,0,0,0, 0,1,0,0, 0,0,0,0, 0,0,0,1)` flattens Z on the
    // outer Border's visual (M33 = 0).
    let flattening: [f32; 16] = [
        1.0, 0.0, 0.0, 0.0, //
        0.0, 1.0, 0.0, 0.0, //
        0.0, 0.0, 0.0, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ];
    UIElement::visual(&outer_flattened).set_transform_matrix(&flattening);
    let snapshot = Compositor::new()
        .commit(
            &UIElement::visual(&outer_flattened),
            &factory,
            (150, 100),
            1.0,
        );
    let mut target = factory.create_software_target(150, 100).expect("target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let flattened_pixels = target.read_pixels();
    assert_eq!(
        flattened_pixels, expected_pixels,
        "the flattened panel renders identically to the unflattened one"
    );
}

// --- Task 2: FlowDirection layout clip, Canvas z-order, Grid re-entrant add, viewbox ----------

/// Uno `Given_FlowDirection.CreateRedLimeColumns`: a two-column Grid, red in column 0, lime in
/// column 1.
fn red_lime_columns() -> Strong<DependencyObject> {
    let grid = Grid::create();
    let columns = Grid::column_definitions(&grid);
    for _ in 0..2 {
        let definition = ColumnDefinition::create();
        set(
            &definition,
            PROP_COLUMNDEFINITION_WIDTH,
            Value::Struct(StructValue::GridLength(GridLength {
                value: 1.0,
                unit: GridUnitType::Star,
            })),
        );
        ColumnDefinitionCollection::append(&columns, Value::Object(definition)).expect("column");
    }
    let red = Border::create();
    set(&red, PROP_BORDER_BACKGROUND, Value::Object(solid(RED)));
    let lime = Border::create();
    set(&lime, PROP_BORDER_BACKGROUND, Value::Object(solid(LIME)));
    set(&lime, PROP_GRID_COLUMN, Value::I32(1));
    append(&grid, &red);
    append(&grid, &lime);
    grid
}

/// Uno `Given_FlowDirection.When_RTL_Element_Overflows_LTR_Slot`: a right-to-left element at the
/// boundary of a left-to-right layout has its layout clip mirrored along with its content, so the
/// visible part is its last column (lime).
#[test]
fn when_rtl_element_overflows_ltr_slot() {
    let (root, factory) = new_root(100.0, 40.0, 1.0);
    let host = Grid::create();
    set(&host, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(100.0));
    set(&host, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(40.0));
    set(&host, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&host, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
    set(&host, PROP_PANEL_BACKGROUND, Value::Object(solid(WHITE)));

    let rtl_element = Border::create();
    set(&rtl_element, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(200.0));
    set(&rtl_element, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(40.0));
    set(&rtl_element, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, Value::Enum(RTL));
    set(&rtl_element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    Border::set_child(&rtl_element, Some(&red_lime_columns())).expect("Child");
    append(&host, &rtl_element);
    root.set_content(&host);

    let pixels = render(&root, &factory, 100, 40);
    let at = pixel(&pixels, 100, 50, 20);
    assert!(is_color(at, LIME, 20), "host (50,20) shows lime: {at:?}");
}

/// Uno `Given_FlowDirection.When_RTL_Element_Overflows_Nested_RTL_LTR_RTL`.
#[test]
fn when_rtl_element_overflows_nested_rtl_ltr_rtl() {
    let (root, factory) = new_root(150.0, 40.0, 1.0);
    let rtl_element = Border::create();
    set(&rtl_element, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(200.0));
    set(&rtl_element, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(40.0));
    set(&rtl_element, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, Value::Enum(RTL));
    set(&rtl_element, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    Border::set_child(&rtl_element, Some(&red_lime_columns())).expect("Child");

    let ltr_host = Grid::create();
    set(&ltr_host, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(150.0));
    set(&ltr_host, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(40.0));
    set(&ltr_host, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, Value::Enum(LTR));
    set(&ltr_host, PROP_PANEL_BACKGROUND, Value::Object(solid(WHITE)));
    append(&ltr_host, &rtl_element);

    let rtl_outer = Grid::create();
    set(&rtl_outer, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(150.0));
    set(&rtl_outer, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(40.0));
    set(&rtl_outer, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, Value::Enum(RTL));
    set(&rtl_outer, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&rtl_outer, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
    append(&rtl_outer, &ltr_host);

    let outer_root = Grid::create();
    set(&outer_root, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&outer_root, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
    append(&outer_root, &rtl_outer);
    root.set_content(&outer_root);

    let pixels = render(&root, &factory, 150, 40);
    let y = 20;
    let left = pixel(&pixels, 150, 25, y);
    let middle = pixel(&pixels, 150, 75, y);
    let right = pixel(&pixels, 150, 125, y);
    assert!(is_color(left, LIME, 20), "x=25 is lime: {left:?}");
    assert!(is_color(middle, LIME, 20), "x=75 is lime: {middle:?}");
    assert!(is_color(right, RED, 20), "x=125 is red: {right:?}");
}

/// Uno `Given_FlowDirection.When_RTL_Panel_Overflows_LTR_Slot`: a Panel's layout clip is an
/// ancestor clip in parent coordinates and is mirrored there too.
#[test]
fn when_rtl_panel_overflows_ltr_slot() {
    let (root, factory) = new_root(200.0, 40.0, 1.0);
    let rtl_panel = red_lime_columns();
    set(&rtl_panel, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(200.0));
    set(&rtl_panel, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(40.0));
    set(&rtl_panel, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, Value::Enum(RTL));
    set(&rtl_panel, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));

    let host = Grid::create();
    set(&host, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(100.0));
    set(&host, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(40.0));
    set(&host, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&host, PROP_PANEL_BACKGROUND, Value::Object(solid(WHITE)));
    append(&host, &rtl_panel);

    let outer_root = Grid::create();
    set(&outer_root, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(200.0));
    set(&outer_root, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&outer_root, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
    set(&outer_root, PROP_PANEL_BACKGROUND, Value::Object(solid(BLUE)));
    append(&outer_root, &host);
    root.set_content(&outer_root);

    let pixels = render(&root, &factory, 200, 40);
    let white = pixel(&pixels, 200, 50, 20);
    let red = pixel(&pixels, 200, 150, 20);
    assert!(is_color(white, WHITE, 20), "x=50 is white: {white:?}");
    assert!(is_color(red, RED, 20), "x=150 is red: {red:?}");
}

/// Uno `Given_FlowDirection.When_RTL_TextBlock_Overflows_Slot` (issue #24423): left-to-right text
/// in a right-to-left layout starts at the right edge and overflows on the left, so only its end
/// (the lime run) is visible.
#[test]
fn when_rtl_text_block_overflows_slot() {
    let (root, factory) = new_root(100.0, 40.0, 1.0);
    let text_block = TextBlock::create();
    set(&text_block, PROP_TEXTBLOCK_FONTSIZE, Value::F64(24.0));
    let inlines = TextBlock::inlines(&text_block);
    let red_run = uno_element::Run::create();
    uno_element::Run::set_text(&red_run, "WWWWWWWWWW").expect("Text");
    set(&red_run, PROP_TEXTELEMENT_FOREGROUND, Value::Object(solid(RED)));
    let lime_run = uno_element::Run::create();
    uno_element::Run::set_text(&lime_run, "WWWWWWWW").expect("Text");
    set(&lime_run, PROP_TEXTELEMENT_FOREGROUND, Value::Object(solid(LIME)));
    uno_element::InlineCollection::append(&inlines, Value::Object(red_run)).expect("inline");
    uno_element::InlineCollection::append(&inlines, Value::Object(lime_run)).expect("inline");

    let host = Grid::create();
    set(&host, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(100.0));
    set(&host, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(40.0));
    set(&host, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, Value::Enum(RTL));
    set(&host, PROP_PANEL_BACKGROUND, Value::Object(solid(WHITE)));
    append(&host, &text_block);

    let outer_root = Grid::create();
    set(&outer_root, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&outer_root, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
    append(&outer_root, &host);
    root.set_content(&outer_root);

    let pixels = render(&root, &factory, 100, 40);
    assert!(
        has_color(&pixels, 100, 40, 0, 0, 25, 40, LIME, 20),
        "lime in the left quarter"
    );
    assert!(
        has_color(&pixels, 100, 40, 75, 0, 100, 40, LIME, 20),
        "lime in the right quarter"
    );
    assert!(
        !has_color(&pixels, 100, 40, 0, 0, 100, 40, RED, 20),
        "no red is visible"
    );
}

// --- Grid child added during measure -----------------------------------------------------------

struct GridAdderState {
    grid: Option<Strong<DependencyObject>>,
    added: bool,
    was_arranged: bool,
}

thread_local! {
    static GRID_ADDER_STATE: RefCell<HashMap<usize, GridAdderState>> =
        RefCell::new(HashMap::new());
}

fn grid_adder_for_each_child(
    element: &DependencyObject,
    f: &mut dyn FnMut(&Strong<DependencyObject>),
) {
    let Some(children) = Panel::children(element) else {
        return;
    };
    for index in 0..UIElementCollection::size(&children) {
        if let Ok(Value::Object(child)) = UIElementCollection::get_at(&children, index) {
            f(&child);
        }
    }
}

/// Uno `GridAdder.MeasureOverride`: adds a collapsed `GridWithColumns` child on the first measure
/// pass, then measures it directly and returns its desired size.
fn grid_adder_measure(element: &DependencyObject, available: SizeF) -> SizeF {
    let ptr = address(element);
    let grid = GRID_ADDER_STATE.with(|states| {
        let mut states = states.borrow_mut();
        let state = states.entry(ptr).or_insert(GridAdderState {
            grid: None,
            added: false,
            was_arranged: false,
        });
        if !state.added {
            state.added = true;
            let outer = Grid::create();
            let inner = Grid::create();
            let columns = Grid::column_definitions(&inner);
            let star = ColumnDefinition::create();
            set(
                &star,
                PROP_COLUMNDEFINITION_WIDTH,
                Value::Struct(StructValue::GridLength(GridLength {
                    value: 1.0,
                    unit: GridUnitType::Star,
                })),
            );
            let auto = ColumnDefinition::create();
            set(
                &auto,
                PROP_COLUMNDEFINITION_WIDTH,
                Value::Struct(StructValue::GridLength(GridLength {
                    value: 1.0,
                    unit: GridUnitType::Auto,
                })),
            );
            ColumnDefinitionCollection::append(&columns, Value::Object(star)).expect("column");
            ColumnDefinitionCollection::append(&columns, Value::Object(auto)).expect("column");
            let border = Border::create();
            set(&border, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(27.0));
            let text = TextBlock::create();
            TextBlock::set_text(&text, Value::Str("InGrid".into())).expect("Text");
            set(&text, PROP_GRID_COLUMN, Value::I32(1));
            append(&inner, &border);
            append(&inner, &text);
            append(&outer, &inner);
            set(&outer, PROP_UIELEMENT_VISIBILITY, Value::Enum(1));
            let children = Panel::children(element).expect("children");
            UIElementCollection::insert_at(&children, 0, Value::Object(outer.clone()))
                .expect("insert grid");
            state.grid = Some(outer);
        }
        state.grid.clone()
    });
    let grid = grid.expect("grid added");
    UIElement::measure(&grid, available);
    UIElement::desired_size(&grid)
}

/// Uno `GridAdder.ArrangeOverride`: makes the added grid visible and arranges it at the final
/// size.
fn grid_adder_arrange(element: &DependencyObject, final_size: RectF) -> SizeF {
    let ptr = address(element);
    let grid = GRID_ADDER_STATE.with(|states| {
        let mut states = states.borrow_mut();
        let state = states.entry(ptr).or_insert(GridAdderState {
            grid: None,
            added: false,
            was_arranged: false,
        });
        state.was_arranged = true;
        state.grid.clone()
    });
    if let Some(grid) = grid {
        set(&grid, PROP_UIELEMENT_VISIBILITY, Value::Enum(0));
        UIElement::arrange(
            &grid,
            RectF {
                x: 0.0,
                y: 0.0,
                width: final_size.width,
                height: final_size.height,
            },
        );
    }
    SizeF {
        width: final_size.width,
        height: final_size.height,
    }
}

fn create_grid_adder(type_index: TypeIndex) -> Strong<DependencyObject> {
    Panel::create_with_vtable(type_index, &GRID_ADDER_VTABLE)
}

static GRID_ADDER_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_PANEL),
    base: Some(Panel::class_vtable()),
    create: Some(create_grid_adder),
    for_each_child: Some(grid_adder_for_each_child),
    measure_override: Some(grid_adder_measure),
    arrange_override: Some(grid_adder_arrange),
    ..ClassVTable::EMPTY
};

/// Uno `Given_Grid.When_Child_Added_Measure_And_Visible_Arrange`: a child added to a Grid's
/// parent during its measure pass, made visible and arranged in the same layout, is measured and
/// arranged visibly.
#[test]
fn when_child_added_measure_and_visible_arrange() {
    GRID_ADDER_STATE.with(|states| states.borrow_mut().clear());
    let (root, _factory) = new_root(200.0, 200.0, 1.0);
    let adder = create_grid_adder(TypeIndex(TYPE_PANEL));
    set(&adder, PROP_FRAMEWORKELEMENT_MINWIDTH, Value::F64(5.0));
    set(&adder, PROP_FRAMEWORKELEMENT_MINHEIGHT, Value::F64(5.0));
    // The test host arranges the root content at its desired size (top-left).
    set(&adder, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&adder, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
    root.set_content(&adder);
    root.pump();
    root.layout().expect("layout");

    let (was_arranged, grid) = GRID_ADDER_STATE.with(|states| {
        let states = states.borrow();
        let state = states.get(&address(&adder)).expect("GridAdder state");
        (state.was_arranged, state.grid.clone())
    });
    assert!(was_arranged, "GridAdder was arranged");
    let grid = grid.expect("the added grid");
    assert_eq!(
        grid.get_value(PropertyIndex(PROP_UIELEMENT_VISIBILITY)),
        Value::Enum(0),
        "the added grid is Visible"
    );
    let size = UIElement::render_size(&grid);
    assert_eq!(size.height, 27.0, "the added grid is 27 high");
    assert!(size.width > 0.0, "the added grid has positive width");
}

// --- Canvas z-order in composition -------------------------------------------------------------

fn z_index(child: &DependencyObject, value: i32) {
    set(child, PROP_CANVAS_ZINDEX, Value::I32(value));
}

/// Builds the `CanvasZIndex` scene's first canvas (ZIndex-ordered), second canvas (collection
/// order) or third grid (ZIndex with margins) and returns the root plus the named borders.
fn build_canvas_z_index(mode: &str) -> (support::TestRoot, SkiaDrawingFactory, Vec<Strong<DependencyObject>>) {
    let width: f64 = if mode == "grid" { 180.0 } else { 170.0 };
    let (root, factory) = new_root(width as f32, 240.0, 1.0);
    let container: Strong<DependencyObject> = if mode == "grid" {
        Grid::create()
    } else {
        Canvas::create()
    };
    set(&container, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(width));
    set(&container, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(240.0));
    set(&container, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&container, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));

    let place = |child: &DependencyObject, left: f64, top: f64| {
        if mode == "grid" {
            set(
                child,
                PROP_FRAMEWORKELEMENT_MARGIN,
                Value::Struct(StructValue::Thickness(Thickness {
                    left,
                    top,
                    right: 0.0,
                    bottom: 0.0,
                })),
            );
            set(child, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
            set(child, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
        } else {
            set(child, PROP_CANVAS_LEFT, Value::F64(left));
            set(child, PROP_CANVAS_TOP, Value::F64(top));
        }
    };

    let red = fixed_border(120.0, 40.0, RED);
    let green = fixed_border(40.0, 120.0, GREEN);
    let blue = fixed_border(80.0, 40.0, BLUE);
    let brown = Ellipse::create();
    set(&brown, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(18.0));
    set(&brown, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(18.0));
    set(
        &brown,
        uno_meta::tables::PROP_SHAPE_FILL,
        Value::Object(solid(BROWN)),
    );

    place(&red, 60.0, 40.0);
    place(&green, 100.0, 40.0);
    place(&blue, 100.0, 80.0);
    place(&brown, 110.0, 90.0);

    if mode == "collection" {
        append(&container, &red);
        append(&container, &green);
        append(&container, &blue);
        append(&container, &brown);
    } else {
        z_index(&red, 10);
        z_index(&green, 20);
        z_index(&blue, 30);
        z_index(&brown, 60);
        // XAML order: the brown ellipse first, then blue, green, red.
        append(&container, &brown);
        append(&container, &blue);
        append(&container, &green);
        append(&container, &red);
    }
    root.set_content(&container);
    (root, factory, vec![red, green, blue, brown])
}

/// Uno `Given_Canvas_Measurement.When_Verify_Canvas_ZIndex`: Canvas.ZIndex reorders the drawn
/// children in a Canvas and in a Grid, matching collection order in the un-indexed Canvas.
#[test]
fn when_verify_canvas_zindex() {
    for mode in ["zindex", "collection", "grid"] {
        let (root, factory, _children) = build_canvas_z_index(mode);
        let pixels = render(&root, &factory, 180, 240);
        // Red border (60..180, 40..80) is covered at its centre (120,60) by the green border.
        let red_center = pixel(&pixels, 180, 120, 60);
        assert!(is_color(red_center, GREEN, 20), "{mode}: red centre is green: {red_center:?}");
        // Green border (100..140, 40..160): centre (120,100) is covered by the brown ellipse.
        let green_center = pixel(&pixels, 180, 120, 100);
        assert!(is_color(green_center, BROWN, 20), "{mode}: green centre is brown: {green_center:?}");
        // Green right edge (139,100) is covered by the blue border (100..180, 80..120).
        let green_edge = pixel(&pixels, 180, 139, 100);
        assert!(is_color(green_edge, BLUE, 20), "{mode}: green right edge is blue: {green_edge:?}");
    }
}

// --- ShapeVisual composition viewbox -----------------------------------------------------------

fn shape_factory() -> SkiaDrawingFactory {
    SkiaDrawingFactory::load_default().expect("load skia")
}

fn render_composition(compositor: &Compositor, root: &uno_composition::Visual, width: u32, height: u32) -> Vec<u8> {
    let factory = shape_factory();
    let snapshot = compositor.commit(root, &factory, (width, height), 1.0);
    let mut target = factory.create_software_target(width, height).expect("target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    target.read_pixels()
}

/// Uno `Given_ShapeVisual.When_ShapeVisual_ViewBox_Shape_Combinations`: the ShapeVisual's
/// ViewBox maps its `(Offset, Size)` source rect onto the visual's size, scaling and offsetting
/// the shapes.
#[test]
fn when_shape_visual_view_box_shape_combinations() {
    let compositor = Compositor::new();
    for &shape_visual_size in &[20.0f32, 40.0, 80.0] {
        for &sprite_offset in &[-40.0f32, -20.0, 20.0, 40.0] {
            for &viewbox_size in &[20.0f32, 40.0, 80.0, 160.0] {
                for &viewbox_offset in &[20.0f32, 40.0, 80.0] {
                    let shape_visual = compositor.create_shape_visual();
                    shape_visual.as_visual().set_size(shape_visual_size, shape_visual_size);
                    let sprite = compositor.create_sprite_shape();
                    let geometry = compositor.create_rectangle_geometry();
                    geometry.set_size(40.0, 40.0);
                    sprite.set_geometry(Some(&geometry.as_geometry()));
                    sprite.set_offset(sprite_offset, sprite_offset);
                    let blue = compositor.create_color_brush_with_color(BLUE);
                    sprite.set_fill_brush(Some(&blue.as_brush()));
                    shape_visual.shapes().add(&sprite);
                    let view_box = compositor.create_view_box();
                    view_box.set_size(viewbox_size, viewbox_size);
                    view_box.set_offset(viewbox_offset, viewbox_offset);
                    shape_visual.set_view_box(Some(&view_box));

                    let width = shape_visual_size as u32;
                    let pixels = render_composition(
                        &compositor,
                        shape_visual.as_visual(),
                        width,
                        width,
                    );
                    // The viewbox mapping: p' = (p - viewbox.offset) * size / viewbox.size.
                    let sx = shape_visual_size / viewbox_size;
                    let sy = shape_visual_size / viewbox_size;
                    let left = ((sprite_offset - viewbox_offset) * sx).max(0.0);
                    let top = ((sprite_offset - viewbox_offset) * sy).max(0.0);
                    let right = ((sprite_offset + 40.0 - viewbox_offset) * sx).min(shape_visual_size);
                    let bottom = ((sprite_offset + 40.0 - viewbox_offset) * sy).min(shape_visual_size);
                    let label = format!(
                        "size {shape_visual_size}, sprite {sprite_offset}, viewbox {viewbox_size}@{viewbox_offset}"
                    );
                    if right > left + 1.0 && bottom > top + 1.0 {
                        let cx = ((left + right) / 2.0) as u32;
                        let cy = ((top + bottom) / 2.0) as u32;
                        let at = pixel(&pixels, width, cx, cy);
                        if !is_color(at, BLUE, 10) {
                            let blue_count = (0..width).flat_map(|y| (0..width).map(move |x| (x, y)))
                                .filter(|&(x, y)| is_color(pixel(&pixels, width, x, y), BLUE, 10)).count();
                            eprintln!("DEBUG {label}: at=({cx},{cy}) {at:?} blue_count={blue_count} bounds=({left},{top},{right},{bottom})");
                        }
                        assert!(is_color(at, BLUE, 10), "{label}: expected blue at ({cx},{cy}): {at:?}");
                    }
                    // The corners outside the mapped shape stay clear.
                    if left > 1.0 {
                        let at = pixel(&pixels, width, 0, 0);
                        assert!(!is_color(at, BLUE, 10), "{label}: (0,0) is not blue: {at:?}");
                    }
                }
            }
        }
    }
}

/// Uno `Given_ShapeVisual.When_ShapeVisual_ViewBox_Then_Children_Not_Scaled`: a ViewBox scales
/// the ShapeVisual's shapes, not its child visuals.
#[test]
fn when_shape_visual_view_box_then_children_not_scaled() {
    let compositor = Compositor::new();
    let mut shots = Vec::new();
    for green_as_child in [true, false] {
        let root = compositor.create_container_visual();
        let shape_visual = compositor.create_shape_visual();
        shape_visual.as_visual().set_size(100.0, 100.0);
        let square = compositor.create_sprite_shape();
        let geometry = compositor.create_rectangle_geometry();
        geometry.set_size(10.0, 10.0);
        square.set_geometry(Some(&geometry.as_geometry()));
        let red = compositor.create_color_brush_with_color(RED);
        square.set_fill_brush(Some(&red.as_brush()));
        shape_visual.shapes().add(&square);
        let view_box = compositor.create_view_box();
        view_box.set_size(50.0, 50.0);
        shape_visual.set_view_box(Some(&view_box));

        let green = compositor.create_sprite_visual();
        green.set_size(20.0, 20.0);
        green.set_offset(60.0, 60.0, 0.0);
        let green_brush = compositor.create_color_brush_with_color(GREEN);
        green.set_brush(Some(&green_brush.as_brush()));

        root.children().insert_at_top(shape_visual.as_visual()).expect("insert");
        if green_as_child {
            shape_visual.as_container().children().insert_at_top(green.as_visual()).expect("insert");
        } else {
            root.children().insert_at_top(green.as_visual()).expect("insert");
        }
        let pixels = render_composition(&compositor, root.as_visual(), 100, 100);
        // The red 10x10 square scales 2x to 20x20 at the top-left.
        assert!(is_color(pixel(&pixels, 100, 10, 10), RED, 10), "red square scaled 2x");
        // The green 20x20 child visual stays at (60,60) unscaled.
        assert!(is_color(pixel(&pixels, 100, 70, 70), GREEN, 10), "green child unscaled");
        shots.push(pixels);
    }
    assert_eq!(shots[0], shots[1], "the child and sibling renderings are identical");
}

// --- Plan 12-07: elements that move in the tree -------------------------------------------------

fn container_of(element: &DependencyObject) -> ContainerVisual {
    ContainerVisual::try_from_object(&UIElement::visual(element).composition_object())
        .expect("container visual")
}

fn detach(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    assert!(UIElementCollection::remove(&children, &Value::Object(child.clone())));
}

/// Asserts that each parent shows exactly these children, in this order, and is their parent.
fn assert_shown(tree: &[(&Strong<DependencyObject>, &[&Strong<DependencyObject>])]) {
    for (index, (parent, children)) in tree.iter().enumerate() {
        let parent = container_of(parent);
        let shown = parent.children().to_vec();
        assert_eq!(shown.len(), children.len(), "the number of children of parent {index}");
        for (visual, child) in shown.iter().zip(*children) {
            let child = container_of(child);
            assert!(visual.same_object(&child), "the order in parent {index}");
            assert!(child.parent().is_some_and(|visual| visual.same_object(&parent)));
        }
    }
}

/// A 100x20 window with a red and a blue 20x20 box in two canvases, 50 apart.
struct Move {
    root: support::TestRoot,
    factory: SkiaDrawingFactory,
    panels: [Strong<DependencyObject>; 2],
    boxes: [Strong<DependencyObject>; 2],
}

impl Move {
    fn new() -> Move {
        let (root, factory) = new_root(100.0, 20.0, 1.0);
        let content = Canvas::create();
        let panels = [Canvas::create(), Canvas::create()];
        let boxes = [fixed_border(20.0, 20.0, RED), fixed_border(20.0, 20.0, BLUE)];
        for (panel, child) in panels.iter().zip(&boxes) {
            append(&content, panel);
            append(panel, child);
        }
        set(&panels[1], PROP_CANVAS_LEFT, Value::F64(50.0));
        root.set_content(&content);
        let scene = Move { root, factory, panels, boxes };
        scene.assert_painted([RED, BLUE]);
        scene
    }

    /// The colours at the left edges of the two canvases in the next frame.
    fn assert_painted(&self, expected: [u32; 2]) {
        let pixels = render(&self.root, &self.factory, 100, 20);
        for (x, argb) in [10, 60].into_iter().zip(expected) {
            let actual = pixel(&pixels, 100, x, 10);
            assert!(is_color(actual, argb, 1), "at {x}: {actual:?} is not {argb:#010x}");
        }
    }
}

/// The first panel of the tree is synchronised first, so with `from` 0 the old parent has let the
/// child go already, and with `from` 1 it still shows it when the new parent wants it.
#[test]
fn an_element_that_moves_to_another_panel_shows_there_only() {
    for (from, painted) in [(0, [TRANSPARENT, RED]), (1, [BLUE, TRANSPARENT])] {
        let scene = Move::new();
        let to = 1 - from;
        let [first, second] = [&scene.boxes[to], &scene.boxes[from]];
        detach(&scene.panels[from], second);
        append(&scene.panels[to], second);
        scene.assert_painted(painted);
        assert_shown(&[(&scene.panels[from], &[]), (&scene.panels[to], &[first, second])]);
    }
}

#[test]
fn two_panels_that_swap_their_children_both_show_the_right_one() {
    let scene = Move::new();
    let ([a, b], [red, blue]) = (&scene.panels, &scene.boxes);
    detach(a, red);
    detach(b, blue);
    append(a, blue);
    append(b, red);
    scene.assert_painted([BLUE, RED]);
    assert_shown(&[(a, &[blue]), (b, &[red])]);

    // The next frame inserts nothing: only an insert or a removal sets this flag, and only
    // reading the render order clears it.
    let containers = [a, b].map(|panel| container_of(panel));
    for container in &containers {
        let _ = container.children_in_render_order();
    }
    scene.assert_painted([BLUE, RED]);
    for container in &containers {
        assert!(!container.is_children_render_order_dirty(), "a child was inserted again");
    }
}

/// A panel and its child change places, and a capture of the new parent comes before the next
/// frame. The capture synchronises only that parent, which still hangs under its new child.
#[test]
fn a_capture_of_an_element_that_changed_places_with_its_parent() {
    let (root, factory) = new_root(40.0, 40.0, 1.0);
    let content = Canvas::create();
    let [outer, inner] = [(40.0, RED), (20.0, BLUE)].map(|(size, argb)| {
        let panel = Canvas::create();
        set(&panel, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(size));
        set(&panel, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(size));
        set(&panel, PROP_PANEL_BACKGROUND, Value::Object(solid(argb)));
        panel
    });
    append(&content, &outer);
    append(&outer, &inner);
    root.set_content(&content);
    render(&root, &factory, 40, 40);
    assert_shown(&[(&content, &[&outer]), (&outer, &[&inner])]);

    detach(&content, &outer);
    detach(&outer, &inner);
    append(&content, &inner);
    append(&inner, &outer);
    let mut bitmap = RenderTargetBitmap::new(&factory);
    let _ = bitmap.render_to_size_async(&inner, 20, 20).expect("capture");
    assert_shown(&[(&inner, &[&outer]), (&outer, &[])]);

    let pixels = render(&root, &factory, 40, 40);
    assert!(is_color(pixel(&pixels, 40, 10, 10), RED, 1), "the new child covers its parent");
    assert_shown(&[(&content, &[&inner]), (&inner, &[&outer]), (&outer, &[])]);
}

// --- Task 3: Panel border painting, nine-grid brush child visual, rotated focus visual ---------

/// Uno `Given_SolidColorBrush_UITest.When_SolidColorBrush_Color_Changed`: mutating an existing
/// SolidColorBrush's Color (rather than replacing the brush instance) must still invalidate the
/// render of every owner that references it: a Border's BorderBrush, a Grid's BorderBrush, an
/// Ellipse's Stroke and an Ellipse's Fill.
#[test]
fn when_solid_color_brush_color_changed() {
    let (root, factory) = new_root(190.0, 295.0, 1.0);
    let canvas = Canvas::create();
    set(&canvas, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(190.0));
    set(&canvas, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(295.0));

    let border_brush = solid(GREEN);
    let border = Border::create();
    set(&border, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(190.0));
    set(&border, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(70.0));
    set(&border, PROP_CANVAS_TOP, Value::F64(0.0));
    set(
        &border,
        PROP_BORDER_BORDERTHICKNESS,
        Value::Struct(StructValue::Thickness(Thickness {
            left: 15.0,
            top: 15.0,
            right: 15.0,
            bottom: 15.0,
        })),
    );
    set(
        &border,
        PROP_BORDER_CORNERRADIUS,
        Value::Struct(StructValue::CornerRadius(uno_types::CornerRadius {
            top_left: 5.0,
            top_right: 5.0,
            bottom_right: 5.0,
            bottom_left: 5.0,
        })),
    );
    set(&border, PROP_BORDER_BORDERBRUSH, Value::Object(border_brush.clone()));

    let grid_brush = solid(INDIAN_RED);
    let grid = Grid::create();
    set(&grid, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(190.0));
    set(&grid, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(70.0));
    set(&grid, PROP_CANVAS_TOP, Value::F64(75.0));
    set(
        &grid,
        PROP_GRID_BORDERTHICKNESS,
        Value::Struct(StructValue::Thickness(Thickness {
            left: 15.0,
            top: 15.0,
            right: 15.0,
            bottom: 15.0,
        })),
    );
    set(
        &grid,
        PROP_GRID_CORNERRADIUS,
        Value::Struct(StructValue::CornerRadius(uno_types::CornerRadius {
            top_left: 5.0,
            top_right: 5.0,
            bottom_right: 5.0,
            bottom_left: 5.0,
        })),
    );
    set(&grid, PROP_GRID_BORDERBRUSH, Value::Object(grid_brush.clone()));

    let stroke_brush = solid(VIOLET);
    let stroke_ellipse = Ellipse::create();
    set(&stroke_ellipse, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(190.0));
    set(&stroke_ellipse, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(70.0));
    set(&stroke_ellipse, PROP_CANVAS_TOP, Value::F64(150.0));
    set(&stroke_ellipse, PROP_SHAPE_STROKETHICKNESS, Value::F64(15.0));
    set(&stroke_ellipse, PROP_SHAPE_STROKE, Value::Object(stroke_brush.clone()));

    let fill_brush = solid(DARK_GOLDENROD);
    let fill_ellipse = Ellipse::create();
    set(&fill_ellipse, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(190.0));
    set(&fill_ellipse, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(70.0));
    set(&fill_ellipse, PROP_CANVAS_TOP, Value::F64(225.0));
    set(&fill_ellipse, PROP_SHAPE_STROKETHICKNESS, Value::F64(15.0));
    set(&fill_ellipse, PROP_SHAPE_STROKE, Value::Object(solid(TRANSPARENT)));
    set(&fill_ellipse, PROP_SHAPE_FILL, Value::Object(fill_brush.clone()));

    append(&canvas, &border);
    append(&canvas, &grid);
    append(&canvas, &stroke_ellipse);
    append(&canvas, &fill_ellipse);
    root.set_content(&canvas);

    let samples = |pixels: &[u8]| -> Vec<[u8; 4]> {
        vec![
            pixel(pixels, 190, 5, 35),
            pixel(pixels, 190, 5, 110),
            pixel(pixels, 190, 5, 185),
            pixel(pixels, 190, 95, 260),
        ]
    };
    let pixels = render(&root, &factory, 190, 295);
    let before = samples(&pixels);
    let expected_before = [GREEN, INDIAN_RED, VIOLET, DARK_GOLDENROD];
    for (index, (actual, expected)) in before.iter().zip(expected_before).enumerate() {
        assert!(is_color(*actual, expected, 15), "sample {index} before: {actual:?} vs {expected:08X}");
    }

    set(&border_brush, PROP_SOLIDCOLORBRUSH_COLOR, Value::Struct(StructValue::Color(color(BLUE))));
    set(&grid_brush, PROP_SOLIDCOLORBRUSH_COLOR, Value::Struct(StructValue::Color(color(BLUE))));
    set(&stroke_brush, PROP_SOLIDCOLORBRUSH_COLOR, Value::Struct(StructValue::Color(color(BLUE))));
    set(&fill_brush, PROP_SOLIDCOLORBRUSH_COLOR, Value::Struct(StructValue::Color(color(BLUE))));

    let pixels = render(&root, &factory, 190, 295);
    let after = samples(&pixels);
    for (index, actual) in after.iter().enumerate() {
        assert!(is_color(*actual, BLUE, 15), "sample {index} after: {actual:?} should be blue");
    }
}

/// A XamlCompositionBrushBase subclass whose `OnConnected` supplies a red, hollow nine-grid
/// composition brush (`Given_XamlCompositionBrushBase.TestBrush`).
fn nine_grid_on_connected(brush: &DependencyObject) {
    let compositor = Compositor::new();
    let source = compositor.create_color_brush_with_color(RED);
    let nine_grid = compositor.create_nine_grid_brush();
    nine_grid.set_source(Some(&source.as_brush()));
    nine_grid.set_is_center_hollow(true);
    nine_grid.set_insets(20.0);
    XamlCompositionBrushBase::set_composition_brush(brush, Some(&nine_grid.as_brush()));
}

static NINE_GRID_BRUSH_VTABLE: ClassVTable = ClassVTable {
    type_index: TypeIndex(TYPE_XAMLCOMPOSITIONBRUSHBASE),
    base: Some(XamlCompositionBrushBase::class_vtable()),
    on_connected: Some(nine_grid_on_connected),
    ..ClassVTable::EMPTY
};

/// Uno `Given_XamlCompositionBrushBase.When_CompositionBrush_Changes`: a XamlCompositionBrushBase
/// on a Grid background paints its nine-grid CompositionBrush (a red hollow frame), and swapping
/// the CompositionBrush repaints the Grid.
#[test]
fn when_composition_brush_changes() {
    let (root, factory) = new_root(200.0, 200.0, 1.0);
    let brush = XamlCompositionBrushBase::create_with_class(&NINE_GRID_BRUSH_VTABLE);
    let grid = Grid::create();
    set(&grid, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(200.0));
    set(&grid, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(200.0));
    set(&grid, PROP_PANEL_BACKGROUND, Value::Object(brush.clone()));
    root.set_content(&grid);

    let pixels = render(&root, &factory, 200, 200);
    // Insets 20, centre hollow: the frame is red, the centre is not.
    for (x, y) in [(5, 5), (10, 100), (100, 10), (190, 190)] {
        let at = pixel(&pixels, 200, x, y);
        assert!(is_color(at, RED, 10), "({x},{y}) is red: {at:?}");
    }
    let centre = pixel(&pixels, 200, 100, 100);
    assert!(!is_color(centre, RED, 10), "the hollow centre is not red: {centre:?}");

    // Swapping the CompositionBrush repaints the Grid.
    let compositor = Compositor::new();
    let blue = compositor.create_color_brush_with_color(BLUE);
    XamlCompositionBrushBase::set_composition_brush(&brush, Some(&blue.as_brush()));
    let pixels = render(&root, &factory, 200, 200);
    let at = pixel(&pixels, 200, 100, 100);
    assert!(is_color(at, BLUE, 10), "the new composition brush paints blue: {at:?}");
}
