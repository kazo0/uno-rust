//! Pixel tests parked on the phase's combined-scene plan (03-23): TextBlock ink placement and
//! brushes, panel child z-order after an indexed insert, and a Border re-rendered at another
//! scale. Each renders through `composition_target::frame` and a Skia raster target, the same
//! path as the headless host.
//!
//! Upstream:
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_TextBlock_ShapingCache.skia.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Composition/Given_VisualCollection.cs
//!   uno@2644c82a6f src/Uno.UI.RuntimeTests/Microsoft/UI/Xaml/Controls/Given_Border.cs

mod support;

use std::rc::Rc;

use uno_base::Strong;
use uno_element::{
    Border, ContentControl, Grid, Panel, RectangleGeometry, TextBlock, UIElement,
    UIElementCollection, composition_target,
};
use uno_gfx::DrawingFactory;
use uno_gfx_skia::SkiaDrawingFactory;
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_CORNERRADIUS, PROP_BRUSH_OPACITY, PROP_CONTROL_FOREGROUND,
    PROP_FRAMEWORKELEMENT_FLOWDIRECTION, PROP_FRAMEWORKELEMENT_HEIGHT,
    PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, PROP_FRAMEWORKELEMENT_MARGIN,
    PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_FRAMEWORKELEMENT_WIDTH, PROP_PANEL_BACKGROUND,
    PROP_SOLIDCOLORBRUSH_COLOR, PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_FOREGROUND,
    PROP_TEXTBLOCK_PADDING,
    PROP_TEXTBLOCK_TEXTWRAPPING, PROP_UIELEMENT_CLIP,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, CornerRadius, Rect, SizeF, Thickness};

const RED: u32 = 0xFFFF_0000;
const BLUE: u32 = 0xFF00_00FF;
const GREEN: u32 = 0xFF00_8000;
const WHITE: u32 = 0xFFFF_FFFF;

// FlowDirection: LeftToRight 0, RightToLeft 1.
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
    set(&brush, PROP_SOLIDCOLORBRUSH_COLOR, Value::Struct(StructValue::Color(color(argb))));
    brush
}

fn set(element: &DependencyObject, property: u32, value: Value) {
    element.set_value(PropertyIndex(property), value).expect("property");
}

/// A rendered frame cropped to one element: RGBA8 rows of `width` pixels.
struct Shot {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

impl Shot {
    fn pixel(&self, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * self.width + x) * 4) as usize;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
    }

    /// Whether any pixel in `[x0, x1) x [y0, y1)` is within `tolerance` of `argb`.
    fn has_color(&self, (x0, y0, x1, y1): (u32, u32, u32, u32), argb: u32, tolerance: i32) -> bool {
        let c = color(argb);
        let expected = [c.r, c.g, c.b, c.a];
        (y0..y1.min(self.height)).any(|y| {
            (x0..x1.min(self.width)).any(|x| {
                self.pixel(x, y)
                    .iter()
                    .zip(expected)
                    .all(|(a, e)| (i32::from(*a) - i32::from(e)).abs() <= tolerance)
            })
        })
    }

    /// Uno `GetRedInk`: the leftmost and rightmost red-ish columns in rows `[top, bottom)`.
    fn red_ink(&self, top: u32, bottom: u32) -> (i64, i64) {
        let (mut left, mut right) = (i64::MAX, -1);
        for y in top..bottom.min(self.height) {
            for x in 0..self.width {
                let [r, g, b, _] = self.pixel(x, y);
                if r > 180 && g < 120 && b < 120 {
                    left = left.min(i64::from(x));
                    right = right.max(i64::from(x));
                }
            }
        }
        (left, right)
    }
}

/// Lays out and renders `root` content at `scale`, then returns the pixels inside `element`'s
/// rendered size at the window origin (the element sits at (0, 0) in every test here).
fn shot(root: &support::TestRoot, factory: &SkiaDrawingFactory, element: &DependencyObject, scale: f32) -> Shot {
    root.pump();
    let snapshot = composition_target::frame(&root.content_root(), factory, 0).expect("frame");
    let (width, height) = snapshot.size_px;
    let mut target = factory.create_software_target(width, height).expect("software target");
    uno_composition::frame_snapshot::replay(&snapshot, target.session());
    let full = target.read_pixels();
    let size = UIElement::render_size(element);
    let crop_w = ((size.width * scale).round() as u32).min(width);
    let crop_h = ((size.height * scale).round() as u32).min(height);
    let mut rgba = Vec::with_capacity((crop_w * crop_h * 4) as usize);
    for y in 0..crop_h {
        let start = ((y * width) * 4) as usize;
        rgba.extend_from_slice(&full[start..start + (crop_w * 4) as usize]);
    }
    Shot {
        width: crop_w,
        height: crop_h,
        rgba,
    }
}

fn new_root(width: f32, height: f32, scale: f32) -> (support::TestRoot, SkiaDrawingFactory) {
    support::install_committed_fonts();
    let root = support::TestRoot::new(SizeF { width, height }, scale);
    (root, SkiaDrawingFactory::load_default().expect("load skia"))
}

// --- TextBlock ink (Given_TextBlock, issue 24904) -------------------------------------------

/// Uno `CreateRedTextBlock` (no explicit TextAlignment).
fn red_text_block(flow_direction: i64) -> Strong<DependencyObject> {
    let block = TextBlock::create();
    set(&block, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(300.0));
    set(&block, PROP_TEXTBLOCK_FONTSIZE, Value::F64(24.0));
    set(&block, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, Value::Enum(flow_direction));
    set(&block, PROP_TEXTBLOCK_FOREGROUND, Value::Object(solid(RED)));
    block
}

fn set_text(block: &DependencyObject, text: &str) {
    TextBlock::set_text(block, Value::Str(Rc::from(text))).expect("Text");
}

/// Uno `LoadOnWhite`: a white, top-left aligned Border around `element`.
fn load_on_white(root: &support::TestRoot, element: &Strong<DependencyObject>) {
    let border = Border::create();
    set(&border, PROP_BORDER_BACKGROUND, Value::Object(solid(WHITE)));
    set(&border, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&border, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
    Border::set_child(&border, Some(element)).expect("Child");
    root.set_content(&border);
}

/// Uno `AssertInkSide`: "L" or "R" for the half the red ink sits in, "C" when it straddles the
/// middle.
fn ink_side(shot: &Shot, context: &str) -> &'static str {
    let (left, right) = shot.red_ink(0, u32::MAX);
    assert!(right >= 0, "no red ink: {context}");
    let middle = f64::from(shot.width) / 2.0;
    if (right as f64) < middle {
        "L"
    } else if (left as f64) > middle {
        "R"
    } else {
        "C"
    }
}

#[test]
fn when_flow_direction_changes_then_text_moves_to_start() {
    let (root, factory) = new_root(400.0, 200.0, 1.0);
    let block = red_text_block(LTR);
    set_text(&block, "abc");
    load_on_white(&root, &block);
    assert_eq!(ink_side(&shot(&root, &factory, &block, 1.0), "LeftToRight"), "L");

    set(&block, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, Value::Enum(RTL));
    assert_eq!(
        ink_side(&shot(&root, &factory, &block, 1.0), "after switching to RightToLeft"),
        "R"
    );
}

/// Given_TextBlock.When_FlowDirection_RightToLeft_Then_Hyperlink_Is_At_Start (both DataRows):
/// an inline Hyperlink in a right-to-left TextBlock lays out at the start (right) edge, Latin or
/// Arabic.
#[test]
fn when_flow_direction_right_to_left_then_hyperlink_is_at_start() {
    for text in ["Link", "\u{0631}\u{0627}\u{0628}\u{0637}"] {
        let (root, factory) = new_root(400.0, 200.0, 1.0);
        let block = red_text_block(RTL);
        let hyperlink = uno_element::text_editing::Hyperlink::create();
        set(
            &hyperlink,
            uno_meta::tables::PROP_TEXTELEMENT_FOREGROUND,
            Value::Object(solid(RED)),
        );
        let run = uno_element::Run::create();
        uno_element::Run::set_text(&run, text).expect("Run.Text");
        uno_element::InlineCollection::append(
            &uno_element::text_editing::Hyperlink::inlines(&hyperlink),
            Value::Object(run),
        )
        .expect("Hyperlink.Inlines");
        uno_element::InlineCollection::append(&TextBlock::inlines(&block), Value::Object(hyperlink))
            .expect("TextBlock.Inlines");
        load_on_white(&root, &block);
        assert_eq!(ink_side(&shot(&root, &factory, &block, 1.0), &format!("Hyperlink '{text}'")), "R");
    }
}

#[test]
fn when_padding() {
    let (root, factory) = new_root(400.0, 200.0, 1.0);
    let block = TextBlock::create();
    set_text(&block, "text");
    set(
        &block,
        PROP_TEXTBLOCK_PADDING,
        Value::Struct(StructValue::Thickness(Thickness {
            left: 50.0,
            top: 50.0,
            right: 50.0,
            bottom: 50.0,
        })),
    );
    set(&block, PROP_TEXTBLOCK_FOREGROUND, Value::Object(solid(RED)));
    set(&block, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&block, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
    root.set_content(&block);
    let shot = shot(&root, &factory, &block, 1.0);
    assert!(shot.has_color((0, 0, shot.width, shot.height), RED, 10), "the text draws");
    assert!(!shot.has_color((0, 0, 50, 50), RED, 10), "no red inside the top-left padding");
}

#[test]
fn when_solid_color_brush_with_opacity() {
    let (root, factory) = new_root(400.0, 200.0, 1.0);
    let block = TextBlock::create();
    set_text(&block, "••••••••");
    set(&block, PROP_TEXTBLOCK_FONTSIZE, Value::F64(24.0));
    let brush = solid(RED);
    set(&brush, PROP_BRUSH_OPACITY, Value::F64(0.5));
    set(&block, PROP_TEXTBLOCK_FOREGROUND, Value::Object(brush));
    set(&block, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(&block, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, Value::Enum(0));
    root.set_content(&block);
    let shot = shot(&root, &factory, &block, 1.0);
    // `Colors.Red.WithOpacity(.5)` over a transparent window: red at alpha 127/128.
    assert!(
        shot.has_color((0, 0, shot.width, shot.height), 0x7FFF_0000, 1),
        "the dots draw red at half opacity"
    );
    assert!(!shot.has_color((0, 0, shot.width, shot.height), RED, 10), "nothing draws fully opaque");
}

// --- Given_TextBlock_ShapingCache ------------------------------------------------------------

const SENTENCE: &str = "The quick brown fox jumps over the lazy dog. Pack my box with five dozen liquor jugs.";

fn wrapped_sentence(width: f64) -> Strong<DependencyObject> {
    let block = TextBlock::create();
    set_text(&block, SENTENCE);
    set(&block, PROP_TEXTBLOCK_TEXTWRAPPING, Value::Enum(2));
    set(&block, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(width));
    set(&block, PROP_TEXTBLOCK_FONTSIZE, Value::F64(24.0));
    block
}

#[test]
fn when_foreground_changes_the_next_layout_uses_the_new_brush() {
    let (root, factory) = new_root(400.0, 300.0, 1.0);
    let block = wrapped_sentence(300.0);
    load_on_white(&root, &block);
    shot(&root, &factory, &block, 1.0);

    set(&block, PROP_TEXTBLOCK_FOREGROUND, Value::Object(solid(RED)));
    set(&block, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(200.0));
    let shot = shot(&root, &factory, &block, 1.0);
    assert!(shot.has_color((0, 0, shot.width, shot.height), RED, 60), "the new brush draws");
}

/// Ported from `Given_TextBlock_ShapingCache.When_Foreground_Changes_To_An_Equal_Brush_The_Old_Brush_Is_Not_Drawn`
/// (`[DataRow(true)]`, `[DataRow(false)]`): once the TextBlock uses another (equal) brush, a
/// change to the old brush must not show when the block repaints. The inherited row sets the
/// brush on the parent ContentControl, which reaches the TextBlock through its default
/// template's ContentPresenter.
#[test]
fn when_foreground_changes_to_an_equal_brush_the_old_brush_is_not_drawn() {
    for inherited in [true, false] {
        let (root, factory) = new_root(400.0, 300.0, 1.0);
        let old_brush = solid(0xFF00_0000);
        let new_brush = solid(0xFF00_0000);
        let block = wrapped_sentence(300.0);
        let parent = ContentControl::create();
        ContentControl::set_content(&parent, Value::Object(block.clone())).expect("Content");
        let set_foreground = |brush: &Strong<DependencyObject>| {
            if inherited {
                set(&parent, PROP_CONTROL_FOREGROUND, Value::Object(brush.clone()));
            } else {
                set(&block, PROP_TEXTBLOCK_FOREGROUND, Value::Object(brush.clone()));
            }
        };
        set_foreground(&old_brush);
        load_on_white(&root, &parent);
        shot(&root, &factory, &block, 1.0);
        assert_eq!(
            block.get_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND)),
            Value::Object(old_brush.clone()),
            "inherited={inherited}: the TextBlock uses the old brush"
        );

        set_foreground(&new_brush);
        set(&block, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(250.0));
        shot(&root, &factory, &block, 1.0);
        set(&old_brush, PROP_SOLIDCOLORBRUSH_COLOR, Value::Struct(StructValue::Color(color(RED))));
        UIElement::invalidate_render(&block);
        let shot = shot(&root, &factory, &block, 1.0);
        assert!(
            !shot.has_color((0, 0, shot.width, shot.height), RED, 60),
            "inherited={inherited}: the old brush is not drawn"
        );
        assert!(
            shot.has_color((0, 0, shot.width, shot.height), 0xFF00_0000, 60),
            "inherited={inherited}: the text draws with the new brush"
        );
    }
}

// --- Given_VisualCollection ------------------------------------------------------------------

fn strip(argb: u32, left: f64) -> Strong<DependencyObject> {
    let border = Border::create();
    set(&border, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(40.0));
    set(&border, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(20.0));
    set(&border, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, Value::Enum(0));
    set(
        &border,
        PROP_FRAMEWORKELEMENT_MARGIN,
        Value::Struct(StructValue::Thickness(Thickness {
            left,
            top: 0.0,
            right: 0.0,
            bottom: 0.0,
        })),
    );
    set(&border, PROP_BORDER_BACKGROUND, Value::Object(solid(argb)));
    border
}

#[test]
fn when_panel_children_insert_then_z_order_follows_index() {
    for insert_index in [0_u32, 1] {
        let (root, factory) = new_root(100.0, 20.0, 1.0);
        let grid = Grid::create();
        set(&grid, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(100.0));
        set(&grid, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(20.0));
        set(&grid, PROP_PANEL_BACKGROUND, Value::Object(solid(WHITE)));
        let children = Panel::children(&grid).expect("children");
        UIElementCollection::append(&children, Value::Object(strip(RED, 0.0))).expect("red");
        UIElementCollection::append(&children, Value::Object(strip(BLUE, 40.0))).expect("blue");
        root.set_content(&grid);
        shot(&root, &factory, &grid, 1.0);

        UIElementCollection::insert_at(&children, insert_index, Value::Object(strip(GREEN, 20.0)))
            .expect("insert green");
        let shot = shot(&root, &factory, &grid, 1.0);
        // red covers 0-40, green 20-60, blue 40-80.
        let at_30 = if insert_index == 0 { RED } else { GREEN };
        assert!(shot.has_color((30, 10, 31, 11), at_30, 10), "index {insert_index}: x=30 is {at_30:08X}");
        assert!(shot.has_color((50, 10, 51, 11), BLUE, 10), "index {insert_index}: x=50 is blue");
        assert!(shot.has_color((70, 10, 71, 11), BLUE, 10), "index {insert_index}: x=70 is blue");
    }
}

// --- Given_Border ----------------------------------------------------------------------------

/// A Border drawn at 1x and then at 3.5x must be recorded again at 3.5x: every edge (the
/// element's own at 0 and the clip's at 150 DIP -> 525 px) lands on a pixel boundary.
#[test]
fn when_rendered_at_another_scale_then_edges_stay_sharp() {
    let (root, factory) = new_root(300.0, 300.0, 1.0);
    let border = Border::create();
    set(&border, PROP_FRAMEWORKELEMENT_WIDTH, Value::F64(300.0));
    set(&border, PROP_FRAMEWORKELEMENT_HEIGHT, Value::F64(300.0));
    set(&border, PROP_BORDER_BACKGROUND, Value::Object(solid(RED)));
    set(
        &border,
        PROP_BORDER_CORNERRADIUS,
        Value::Struct(StructValue::CornerRadius(CornerRadius {
            top_left: 50.0,
            top_right: 50.0,
            bottom_right: 50.0,
            bottom_left: 50.0,
        })),
    );
    let clip = RectangleGeometry::create();
    RectangleGeometry::set_rect(
        &clip,
        Rect {
            x: 0.0,
            y: 0.0,
            width: 150.0,
            height: 150.0,
        },
    )
    .expect("Rect");
    set(&border, PROP_UIELEMENT_CLIP, Value::Object(clip));
    root.set_content(&border);
    shot(&root, &factory, &border, 1.0);

    root.content_root().set_rasterization_scale(3.5);
    let shot = shot(&root, &factory, &border, 3.5);
    assert_eq!((shot.width, shot.height), (1050, 1050));
    for (x, y) in [(0, 350), (350, 0), (524, 350), (350, 524)] {
        assert!(shot.has_color((x, y, x + 1, y + 1), RED, 5), "({x}, {y}) is red: {:?}", shot.pixel(x, y));
    }
}
