//! Shared scene builders for the headless host tests.

#![allow(dead_code)]

use uno_base::Strong;
use uno_element::{
    Border, Canvas, ColumnDefinition, ColumnDefinitionCollection, Grid, Panel,
    RowDefinition, RowDefinitionCollection, StackPanel, UIElementCollection,
};
use uno_meta::metadata_api::PropertyIndex;
use uno_meta::tables::{
    PROP_BORDER_BACKGROUND, PROP_BORDER_BACKGROUNDSIZING, PROP_BORDER_BORDERBRUSH,
    PROP_BORDER_BORDERTHICKNESS, PROP_BORDER_CORNERRADIUS, PROP_BORDER_PADDING,
    PROP_CANVAS_LEFT, PROP_CANVAS_TOP, PROP_COLUMNDEFINITION_WIDTH,
    PROP_FRAMEWORKELEMENT_HEIGHT, PROP_FRAMEWORKELEMENT_MARGIN, PROP_FRAMEWORKELEMENT_WIDTH,
    PROP_GRID_COLUMN, PROP_GRID_COLUMNSPAN, PROP_GRID_ROW, PROP_ROWDEFINITION_HEIGHT,
    PROP_SOLIDCOLORBRUSH_COLOR, PROP_STACKPANEL_SPACING,
};
use uno_props::{DependencyObject, SolidColorBrush, StructValue, Value};
use uno_types::{Color, CornerRadius, GridLength, GridUnitType, Thickness};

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

/// Builds the `border-basic` scene, the Rust counterpart of `BorderScene.cs`: a 200x120 Border
/// with Background #FF2E7D32, BorderBrush #FF1565C0, BorderThickness 3.5, CornerRadius 8,4,12,0
/// and Padding 4 around a smaller Border with Background #80FF0000 and Margin 6.
pub fn build_border_basic() -> Strong<DependencyObject> {
    let root = Border::create();
    root.set_value(
        PropertyIndex(PROP_BORDER_BACKGROUND),
        Value::Object(solid(0xFF2E_7D32)),
    )
    .expect("Background");
    root.set_value(
        PropertyIndex(PROP_BORDER_BORDERBRUSH),
        Value::Object(solid(0xFF15_65C0)),
    )
    .expect("BorderBrush");
    root.set_value(
        PropertyIndex(PROP_BORDER_BORDERTHICKNESS),
        Value::Struct(StructValue::Thickness(thickness(3.5))),
    )
    .expect("BorderThickness");
    root.set_value(
        PropertyIndex(PROP_BORDER_CORNERRADIUS),
        Value::Struct(StructValue::CornerRadius(CornerRadius {
            top_left: 8.0,
            top_right: 4.0,
            bottom_right: 12.0,
            bottom_left: 0.0,
        })),
    )
    .expect("CornerRadius");
    root.set_value(
        PropertyIndex(PROP_BORDER_PADDING),
        Value::Struct(StructValue::Thickness(thickness(4.0))),
    )
    .expect("Padding");
    // InnerBorderEdge is the default; set explicitly so the tree states what it renders.
    root.set_value(PropertyIndex(PROP_BORDER_BACKGROUNDSIZING), Value::Enum(0))
        .expect("BackgroundSizing");

    let child = Border::create();
    child
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(solid(0x80FF_0000)),
        )
        .expect("child Background");
    child
        .set_value(
            PropertyIndex(PROP_FRAMEWORKELEMENT_MARGIN),
            Value::Struct(StructValue::Thickness(thickness(6.0))),
        )
        .expect("child Margin");
    Border::set_child(&root, Some(&child)).expect("Child");
    root
}

fn set_f64(element: &DependencyObject, property: u32, value: f64) {
    element
        .set_value(PropertyIndex(property), Value::F64(value))
        .expect("f64 property");
}

fn set_i32(element: &DependencyObject, property: u32, value: i32) {
    element
        .set_value(PropertyIndex(property), Value::I32(value))
        .expect("i32 property");
}

fn set_enum(element: &DependencyObject, property: u32, value: i64) {
    element
        .set_value(PropertyIndex(property), Value::Enum(value))
        .expect("enum property");
}

fn append_child(parent: &Strong<DependencyObject>, child: &Strong<DependencyObject>) {
    let children = Panel::children(parent).expect("panel children");
    UIElementCollection::append(&children, Value::Object(child.clone())).expect("append child");
}

fn solid_border(name_width: f64, name_height: f64, argb: u32) -> Strong<DependencyObject> {
    let border = Border::create();
    set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, name_width);
    set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, name_height);
    border
        .set_value(PropertyIndex(PROP_BORDER_BACKGROUND), Value::Object(solid(argb)))
        .expect("Background");
    border
}

/// Builds the `panels-basic` scene, the Rust counterpart of `PanelsScene.cs`: a 2x2 Grid
/// (Auto/1* rows and columns) with a StackPanel of three colored Borders, a Canvas with two
/// positioned Borders, and a rounded-corner Border spanning the bottom row.
pub fn build_panels_basic() -> Strong<DependencyObject> {
    let root = Grid::create();

    let rows = Grid::row_definitions(&root);
    let auto_row = RowDefinition::create();
    auto_row
        .set_value(
            PropertyIndex(PROP_ROWDEFINITION_HEIGHT),
            Value::Struct(StructValue::GridLength(GridLength {
                value: 1.0,
                unit: GridUnitType::Auto,
            })),
        )
        .expect("RowDefinition.Height");
    RowDefinitionCollection::append(&rows, Value::Object(auto_row)).expect("append row");
    let star_row = RowDefinition::create();
    star_row
        .set_value(
            PropertyIndex(PROP_ROWDEFINITION_HEIGHT),
            Value::Struct(StructValue::GridLength(GridLength {
                value: 1.0,
                unit: GridUnitType::Star,
            })),
        )
        .expect("RowDefinition.Height");
    RowDefinitionCollection::append(&rows, Value::Object(star_row)).expect("append row");

    let columns = Grid::column_definitions(&root);
    let auto_column = ColumnDefinition::create();
    auto_column
        .set_value(
            PropertyIndex(PROP_COLUMNDEFINITION_WIDTH),
            Value::Struct(StructValue::GridLength(GridLength {
                value: 1.0,
                unit: GridUnitType::Auto,
            })),
        )
        .expect("ColumnDefinition.Width");
    ColumnDefinitionCollection::append(&columns, Value::Object(auto_column)).expect("append col");
    let star_column = ColumnDefinition::create();
    star_column
        .set_value(
            PropertyIndex(PROP_COLUMNDEFINITION_WIDTH),
            Value::Struct(StructValue::GridLength(GridLength {
                value: 1.0,
                unit: GridUnitType::Star,
            })),
        )
        .expect("ColumnDefinition.Width");
    ColumnDefinitionCollection::append(&columns, Value::Object(star_column)).expect("append col");

    let stack = StackPanel::create();
    set_f64(&stack, PROP_STACKPANEL_SPACING, 4.0);
    append_child(&stack, &solid_border(40.0, 12.0, 0xFFE5_3935));
    append_child(&stack, &solid_border(40.0, 12.0, 0xFF43_A047));
    append_child(&stack, &solid_border(40.0, 12.0, 0xFF1E_88E5));
    set_i32(&stack, PROP_GRID_ROW, 0);
    set_i32(&stack, PROP_GRID_COLUMN, 0);
    append_child(&root, &stack);

    let canvas = Canvas::create();
    let canvas_a = solid_border(30.0, 18.0, 0xFFFB_8C00);
    set_f64(&canvas_a, PROP_CANVAS_LEFT, 4.0);
    set_f64(&canvas_a, PROP_CANVAS_TOP, 6.0);
    append_child(&canvas, &canvas_a);
    let canvas_b = solid_border(24.0, 22.0, 0xFF8E_24AA);
    set_f64(&canvas_b, PROP_CANVAS_LEFT, 40.0);
    set_f64(&canvas_b, PROP_CANVAS_TOP, 14.0);
    append_child(&canvas, &canvas_b);
    set_i32(&canvas, PROP_GRID_ROW, 0);
    set_i32(&canvas, PROP_GRID_COLUMN, 1);
    append_child(&root, &canvas);

    let card = Border::create();
    card.set_value(
        PropertyIndex(PROP_BORDER_CORNERRADIUS),
        Value::Struct(StructValue::CornerRadius(CornerRadius {
            top_left: 6.0,
            top_right: 6.0,
            bottom_right: 6.0,
            bottom_left: 6.0,
        })),
    )
    .expect("CornerRadius");
    card.set_value(
        PropertyIndex(PROP_BORDER_BACKGROUND),
        Value::Object(solid(0xFF37_474F)),
    )
    .expect("Background");
    set_i32(&card, PROP_GRID_ROW, 1);
    set_i32(&card, PROP_GRID_COLUMN, 0);
    set_i32(&card, PROP_GRID_COLUMNSPAN, 2);
    append_child(&root, &card);

    root
}

/// Builds the `text-basic` scene, the Rust counterpart of `TextScene.cs`: the textblock-inlines
/// content plus wrapping, CharacterEllipsis, MaxLines 2, LineHeight 28 and an underlined run.
pub fn build_text_basic() -> Strong<DependencyObject> {
    use uno_element::{
        Bold, FontFamily, InlineCollection, Italic, LineBreak, Run, Span, TextBlock, Underline,
    };
    use uno_meta::tables::{
        PROP_FRAMEWORKELEMENT_FLOWDIRECTION, PROP_TEXTBLOCK_CHARACTERSPACING,
        PROP_TEXTBLOCK_FONTFAMILY, PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_FOREGROUND,
        PROP_TEXTBLOCK_LINEHEIGHT, PROP_TEXTBLOCK_MAXLINES,
        PROP_TEXTBLOCK_TEXTTRIMMING, PROP_TEXTBLOCK_TEXTWRAPPING, PROP_TEXTELEMENT_FONTFAMILY,
        PROP_TEXTELEMENT_FONTSIZE, PROP_TEXTELEMENT_FOREGROUND,
    };
    use std::rc::Rc;

    let ink = 0xFF1A_1A1A;
    let red = 0xFFD3_2F2F;

    fn block(name: &str, x: f64, y: f64, argb: u32) -> Strong<DependencyObject> {
        let block = TextBlock::create();
        block
            .set_value(
                PropertyIndex(PROP_TEXTBLOCK_FONTFAMILY),
                Value::Object(FontFamily::create("Noto Sans")),
            )
            .expect("FontFamily");
        set_f64(&block, PROP_TEXTBLOCK_FONTSIZE, 16.0);
        block
            .set_value(
                PropertyIndex(PROP_TEXTBLOCK_FOREGROUND),
                Value::Object(solid(argb)),
            )
            .expect("Foreground");
        set_f64(&block, PROP_CANVAS_LEFT, x);
        set_f64(&block, PROP_CANVAS_TOP, y);
        let _ = name;
        block
    }

    fn run(text: &str) -> Strong<DependencyObject> {
        let run = Run::create();
        Run::set_text(&run, text).expect("Run.Text");
        run
    }

    fn append(collection: &Strong<DependencyObject>, inline: &Strong<DependencyObject>) {
        InlineCollection::append(collection, Value::Object(inline.clone())).expect("append inline");
    }

    fn set_text(block: &DependencyObject, text: &str) {
        TextBlock::set_text(block, Value::Str(Rc::from(text))).expect("TextBlock.Text");
    }

    let root = Canvas::create();

    let runs = block("runs", 8.0, 6.0, ink);
    let runs_inlines = TextBlock::inlines(&runs);
    append(&runs_inlines, &run("Plain "));
    let bold = Bold::create();
    append(&Bold::inlines(&bold), &run("bold"));
    append(&runs_inlines, &bold);
    append(&runs_inlines, &run(" "));
    let italic = Italic::create();
    append(&Italic::inlines(&italic), &run("italic"));
    append(&runs_inlines, &italic);
    append(&runs_inlines, &LineBreak::create());
    append(&runs_inlines, &run("second line"));
    append_child(&root, &runs);

    let span = block("span", 8.0, 52.0, ink);
    let span_inlines = TextBlock::inlines(&span);
    let big = Span::create();
    set_f64(&big, PROP_TEXTELEMENT_FONTSIZE, 20.0);
    big.set_value(
        PropertyIndex(PROP_TEXTELEMENT_FOREGROUND),
        Value::Object(solid(red)),
    )
    .expect("Span.Foreground");
    append(&Span::inlines(&big), &run("Big red "));
    append(&span_inlines, &big);
    let small = Span::create();
    set_f64(&small, PROP_TEXTELEMENT_FONTSIZE, 12.0);
    append(&Span::inlines(&small), &run("small"));
    append(&span_inlines, &small);
    append_child(&root, &span);

    let rtl = block("rtl", 8.0, 84.0, ink);
    set_f64(&rtl, PROP_FRAMEWORKELEMENT_WIDTH, 144.0);
    set_text(&rtl, "Hello مرحبا world مرحبا 123");
    set_enum(&rtl, PROP_TEXTBLOCK_TEXTWRAPPING, 2);
    set_enum(&rtl, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, 1);
    append_child(&root, &rtl);

    let fallback = block("fallback", 8.0, 146.0, ink);
    set_text(&fallback, "नमस्ते 😀 ok");
    append_child(&root, &fallback);

    let spacing = block("spacing", 8.0, 174.0, ink);
    set_text(&spacing, "Spaced out");
    set_i32(&spacing, PROP_TEXTBLOCK_CHARACTERSPACING, 50);
    append_child(&root, &spacing);

    let underline = block("underline", 8.0, 202.0, ink);
    let underline_inlines = TextBlock::inlines(&underline);
    let underlined = Underline::create();
    append(&Underline::inlines(&underlined), &run("Underlined"));
    append(&underline_inlines, &underlined);
    append(&underline_inlines, &run(" text"));
    append_child(&root, &underline);

    let wrap = block("wrap", 164.0, 6.0, ink);
    set_f64(&wrap, PROP_FRAMEWORKELEMENT_WIDTH, 144.0);
    set_text(&wrap, "The quick brown fox jumps over the lazy dog");
    set_enum(&wrap, PROP_TEXTBLOCK_TEXTWRAPPING, 2);
    append_child(&root, &wrap);

    let max_lines = block("maxlines", 164.0, 78.0, ink);
    set_f64(&max_lines, PROP_FRAMEWORKELEMENT_WIDTH, 144.0);
    set_text(
        &max_lines,
        "Wrapping, trimming and MaxLines keep the first two lines and trim the rest with an ellipsis",
    );
    set_enum(&max_lines, PROP_TEXTBLOCK_TEXTWRAPPING, 2);
    set_enum(&max_lines, PROP_TEXTBLOCK_TEXTTRIMMING, 1);
    set_i32(&max_lines, PROP_TEXTBLOCK_MAXLINES, 2);
    set_f64(&max_lines, PROP_TEXTBLOCK_LINEHEIGHT, 28.0);
    append_child(&root, &max_lines);

    let line_height = block("lineheight", 164.0, 140.0, ink);
    set_text(&line_height, "First line\nSecond line");
    set_f64(&line_height, PROP_TEXTBLOCK_LINEHEIGHT, 28.0);
    append_child(&root, &line_height);

    let trim = block("trim", 164.0, 200.0, ink);
    set_f64(&trim, PROP_FRAMEWORKELEMENT_WIDTH, 144.0);
    set_text(&trim, "Character ellipsis on a long single line");
    set_enum(&trim, PROP_TEXTBLOCK_TEXTTRIMMING, 1);
    append_child(&root, &trim);

    let _ = PROP_TEXTELEMENT_FONTFAMILY;
    root
}

/// Builds the `transforms-clips` scene, the Rust counterpart of `TransformsClipsScene.cs`
/// (LAYT-06, LAYT-10): rotated/scaled Borders with RenderTransformOrigin (0.5, 0.5), a
/// CompositeTransform with skew, a RectangleGeometry clip, an Opacity 0.5 parent over
/// overlapping children, a RightToLeft StackPanel, a CornerRadius 16 Border with an overflowing
/// child, and a Border at fractional offsets (10.4, 7.6).
pub fn build_transforms_clips() -> Strong<DependencyObject> {
    use uno_element::{CompositeTransform, RectangleGeometry, RotateTransform, ScaleTransform};
    use uno_meta::tables::{
        PROP_FRAMEWORKELEMENT_FLOWDIRECTION, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT,
        PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, PROP_STACKPANEL_ORIENTATION,
        PROP_UIELEMENT_CLIP, PROP_UIELEMENT_OPACITY, PROP_UIELEMENT_RENDERTRANSFORM,
        PROP_UIELEMENT_RENDERTRANSFORMORIGIN,
    };
    use uno_types::{Point, Rect};

    fn card(left: f64, top: f64, width: f64, height: f64, argb: u32) -> Strong<DependencyObject> {
        let border = solid_border(width, height, argb);
        set_f64(&border, PROP_CANVAS_LEFT, left);
        set_f64(&border, PROP_CANVAS_TOP, top);
        border
    }

    fn set_origin(element: &DependencyObject, x: f64, y: f64) {
        element
            .set_value(
                PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORMORIGIN),
                Value::Struct(StructValue::Point(Point { x, y })),
            )
            .expect("RenderTransformOrigin");
    }

    fn set_render_transform(element: &DependencyObject, transform: &Strong<DependencyObject>) {
        element
            .set_value(
                PropertyIndex(PROP_UIELEMENT_RENDERTRANSFORM),
                Value::Object(transform.clone()),
            )
            .expect("RenderTransform");
    }

    let canvas = Canvas::create();

    append_child(&canvas, &card(10.4, 7.6, 26.0, 14.0, 0xFF00_897B));

    let rotated = card(24.0, 34.0, 44.0, 28.0, 0xFF1E_88E5);
    set_origin(&rotated, 0.5, 0.5);
    let rotate = RotateTransform::create();
    RotateTransform::set_angle(&rotate, 30.0).expect("Angle");
    set_render_transform(&rotated, &rotate);
    append_child(&canvas, &rotated);

    let scaled = card(78.0, 14.0, 36.0, 28.0, 0xFF43_A047);
    set_origin(&scaled, 0.5, 0.5);
    let scale = ScaleTransform::create();
    ScaleTransform::set_scale_x(&scale, 1.25).expect("ScaleX");
    ScaleTransform::set_scale_y(&scale, 0.75).expect("ScaleY");
    set_render_transform(&scaled, &scale);
    append_child(&canvas, &scaled);

    let composite = card(132.0, 14.0, 40.0, 30.0, 0xFFFB_8C00);
    set_origin(&composite, 0.5, 0.5);
    let transform = CompositeTransform::create();
    CompositeTransform::set_skew_x(&transform, 20.0).expect("SkewX");
    CompositeTransform::set_rotation(&transform, 15.0).expect("Rotation");
    CompositeTransform::set_scale_x(&transform, 1.1).expect("ScaleX");
    CompositeTransform::set_translate_x(&transform, 4.0).expect("TranslateX");
    CompositeTransform::set_translate_y(&transform, -2.0).expect("TranslateY");
    set_render_transform(&composite, &transform);
    append_child(&canvas, &composite);

    let clipped = card(200.0, 14.0, 48.0, 32.0, 0xFF8E_24AA);
    let geometry = RectangleGeometry::create();
    RectangleGeometry::set_rect(
        &geometry,
        Rect {
            x: 4.0,
            y: 4.0,
            width: 30.0,
            height: 20.0,
        },
    )
    .expect("Rect");
    clipped
        .set_value(
            PropertyIndex(PROP_UIELEMENT_CLIP),
            Value::Object(geometry),
        )
        .expect("Clip");
    append_child(&canvas, &clipped);

    let opacity_parent = Canvas::create();
    set_f64(&opacity_parent, PROP_FRAMEWORKELEMENT_WIDTH, 62.0);
    set_f64(&opacity_parent, PROP_FRAMEWORKELEMENT_HEIGHT, 46.0);
    set_f64(&opacity_parent, PROP_UIELEMENT_OPACITY, 0.5);
    set_f64(&opacity_parent, PROP_CANVAS_LEFT, 14.0);
    set_f64(&opacity_parent, PROP_CANVAS_TOP, 84.0);
    append_child(&opacity_parent, &card(2.0, 2.0, 34.0, 30.0, 0xFFE5_3935));
    append_child(&opacity_parent, &card(20.0, 10.0, 34.0, 30.0, 0xFF1E_88E5));
    append_child(&canvas, &opacity_parent);

    let rtl_stack = StackPanel::create();
    set_enum(&rtl_stack, PROP_STACKPANEL_ORIENTATION, 1);
    set_f64(&rtl_stack, PROP_STACKPANEL_SPACING, 4.0);
    set_enum(&rtl_stack, PROP_FRAMEWORKELEMENT_FLOWDIRECTION, 1);
    set_f64(&rtl_stack, PROP_CANVAS_LEFT, 96.0);
    set_f64(&rtl_stack, PROP_CANVAS_TOP, 88.0);
    append_child(&rtl_stack, &solid_border(18.0, 16.0, 0xFFD3_2F2F));
    append_child(&rtl_stack, &solid_border(18.0, 16.0, 0xFF38_8E3C));
    append_child(&rtl_stack, &solid_border(18.0, 16.0, 0xFF19_76D2));
    append_child(&canvas, &rtl_stack);

    let rounded = Border::create();
    set_f64(&rounded, PROP_FRAMEWORKELEMENT_WIDTH, 60.0);
    set_f64(&rounded, PROP_FRAMEWORKELEMENT_HEIGHT, 48.0);
    rounded
        .set_value(
            PropertyIndex(PROP_BORDER_CORNERRADIUS),
            Value::Struct(StructValue::CornerRadius(CornerRadius {
                top_left: 16.0,
                top_right: 16.0,
                bottom_right: 16.0,
                bottom_left: 16.0,
            })),
        )
        .expect("CornerRadius");
    rounded
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(solid(0xFF37_474F)),
        )
        .expect("Background");
    let child = Border::create();
    set_f64(&child, PROP_FRAMEWORKELEMENT_WIDTH, 80.0);
    set_f64(&child, PROP_FRAMEWORKELEMENT_HEIGHT, 64.0);
    set_enum(&child, PROP_FRAMEWORKELEMENT_HORIZONTALALIGNMENT, 0);
    set_enum(&child, PROP_FRAMEWORKELEMENT_VERTICALALIGNMENT, 0);
    child
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(solid(0xFFFF_C107)),
        )
        .expect("child Background");
    Border::set_child(&rounded, Some(&child)).expect("Child");
    set_f64(&rounded, PROP_CANVAS_LEFT, 176.0);
    set_f64(&rounded, PROP_CANVAS_TOP, 80.0);
    append_child(&canvas, &rounded);

    let root = Border::create();
    root.set_value(
        PropertyIndex(PROP_BORDER_BACKGROUND),
        Value::Object(solid(0xFFFF_FFFF)),
    )
    .expect("root Background");
    Border::set_child(&root, Some(&canvas)).expect("root Child");
    root
}

/// Builds the `brushes-basic` scene, the Rust counterpart of `BrushesScene.cs` (LAYT-08):
/// linear gradients (relative; absolute + Reflect; Repeat), a radial gradient with an off-centre
/// origin, a solid brush at Opacity 0.5, a RelativeTransform-rotated gradient, a gradient
/// BorderBrush on a rounded Border and a TextBlock whose Foreground is a RadialGradientBrush.
pub fn build_brushes_basic() -> Strong<DependencyObject> {
    use uno_element::{
        FontFamily, GradientBrush, GradientStop, GradientStopCollection, LinearGradientBrush,
        RadialGradientBrush, RotateTransform, TextBlock, XamlCompositionBrushBase,
    };
    use uno_meta::tables::{
        PROP_BRUSH_OPACITY, PROP_BRUSH_RELATIVETRANSFORM, PROP_TEXTBLOCK_FONTFAMILY,
        PROP_TEXTBLOCK_FONTSIZE, PROP_TEXTBLOCK_FOREGROUND,
    };
    use uno_types::Point;

    fn argb(value: u32) -> Color {
        Color {
            a: (value >> 24) as u8,
            r: (value >> 16) as u8,
            g: (value >> 8) as u8,
            b: value as u8,
        }
    }

    fn linear(start: (f64, f64), end: (f64, f64), from: u32, to: u32) -> Strong<DependencyObject> {
        let brush = LinearGradientBrush::create();
        LinearGradientBrush::set_start_point(&brush, Point { x: start.0, y: start.1 })
            .expect("StartPoint");
        LinearGradientBrush::set_end_point(&brush, Point { x: end.0, y: end.1 }).expect("EndPoint");
        let stops = GradientBrush::gradient_stops(&brush).expect("GradientStops");
        GradientStopCollection::append(&stops, Value::Object(GradientStop::with(0.0, argb(from))))
            .expect("stop");
        GradientStopCollection::append(&stops, Value::Object(GradientStop::with(1.0, argb(to))))
            .expect("stop");
        brush
    }

    fn radial(from: u32, to: u32) -> Strong<DependencyObject> {
        let brush = RadialGradientBrush::create();
        let stops = RadialGradientBrush::gradient_stops(&brush);
        GradientStopCollection::append(&stops, Value::Object(GradientStop::with(0.0, argb(from))))
            .expect("stop");
        GradientStopCollection::append(&stops, Value::Object(GradientStop::with(1.0, argb(to))))
            .expect("stop");
        brush
    }

    fn card(
        left: f64,
        top: f64,
        width: f64,
        height: f64,
        background: Strong<DependencyObject>,
    ) -> Strong<DependencyObject> {
        let border = Border::create();
        set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
        set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
        border
            .set_value(PropertyIndex(PROP_BORDER_BACKGROUND), Value::Object(background))
            .expect("Background");
        set_f64(&border, PROP_CANVAS_LEFT, left);
        set_f64(&border, PROP_CANVAS_TOP, top);
        border
    }

    let canvas = Canvas::create();

    append_child(
        &canvas,
        &card(8.0, 8.0, 100.0, 30.0, linear((0.0, 0.0), (1.0, 0.0), 0xFFE5_3935, 0xFF1E_88E5)),
    );

    let reflect = linear((10.0, 0.0), (40.0, 0.0), 0xFF43_A047, 0xFFFB_8C00);
    GradientBrush::set_mapping_mode(&reflect, 0).expect("Absolute");
    GradientBrush::set_spread_method(&reflect, 1).expect("Reflect");
    append_child(&canvas, &card(8.0, 44.0, 100.0, 30.0, reflect));

    let repeat = linear((0.0, 0.0), (0.2, 0.0), 0xFF8E_24AA, 0xFFFF_C107);
    GradientBrush::set_spread_method(&repeat, 2).expect("Repeat");
    append_child(&canvas, &card(8.0, 80.0, 100.0, 30.0, repeat));

    let origin = radial(0xFFFF_FFFF, 0xFF1E_88E5);
    RadialGradientBrush::set_gradient_origin(&origin, Point { x: 0.3, y: 0.3 }).expect("origin");
    append_child(&canvas, &card(120.0, 8.0, 70.0, 70.0, origin));

    let half = solid(0xFF1E_88E5);
    set_f64(&half, PROP_BRUSH_OPACITY, 0.5);
    append_child(&canvas, &card(120.0, 84.0, 70.0, 26.0, half));

    let rotated = linear((0.0, 0.0), (1.0, 0.0), 0xFFE5_3935, 0xFF1E_88E5);
    let rotate = RotateTransform::create();
    RotateTransform::set_angle(&rotate, 90.0).expect("Angle");
    RotateTransform::set_center_x(&rotate, 0.5).expect("CenterX");
    RotateTransform::set_center_y(&rotate, 0.5).expect("CenterY");
    rotated
        .set_value(PropertyIndex(PROP_BRUSH_RELATIVETRANSFORM), Value::Object(rotate))
        .expect("RelativeTransform");
    append_child(&canvas, &card(200.0, 8.0, 50.0, 50.0, rotated));

    let ring = card(196.0, 66.0, 56.0, 44.0, solid(0xFFF5_F5F5));
    ring.set_value(
        PropertyIndex(PROP_BORDER_BORDERTHICKNESS),
        Value::Struct(StructValue::Thickness(thickness(4.0))),
    )
    .expect("BorderThickness");
    ring.set_value(
        PropertyIndex(PROP_BORDER_CORNERRADIUS),
        Value::Struct(StructValue::CornerRadius(CornerRadius {
            top_left: 8.0,
            top_right: 8.0,
            bottom_right: 8.0,
            bottom_left: 8.0,
        })),
    )
    .expect("CornerRadius");
    ring.set_value(
        PropertyIndex(PROP_BORDER_BORDERBRUSH),
        Value::Object(linear((0.0, 0.0), (1.0, 1.0), 0xFF43_A047, 0xFFFB_8C00)),
    )
    .expect("BorderBrush");
    append_child(&canvas, &ring);

    let foreground = radial(0xFFE5_3935, 0xFF1E_88E5);
    XamlCompositionBrushBase::set_fallback_color(&foreground, argb(0xFF6A_1B9A))
        .expect("FallbackColor");
    let text = TextBlock::create();
    TextBlock::set_text(&text, Value::Str(std::rc::Rc::from("Gradient text"))).expect("Text");
    text.set_value(
        PropertyIndex(PROP_TEXTBLOCK_FONTFAMILY),
        Value::Object(FontFamily::create("Noto Sans")),
    )
    .expect("FontFamily");
    set_f64(&text, PROP_TEXTBLOCK_FONTSIZE, 20.0);
    text.set_value(PropertyIndex(PROP_TEXTBLOCK_FOREGROUND), Value::Object(foreground))
        .expect("Foreground");
    set_f64(&text, PROP_CANVAS_LEFT, 8.0);
    set_f64(&text, PROP_CANVAS_TOP, 124.0);
    append_child(&canvas, &text);

    let root = Border::create();
    root.set_value(
        PropertyIndex(PROP_BORDER_BACKGROUND),
        Value::Object(solid(0xFFFF_FFFF)),
    )
    .expect("root Background");
    Border::set_child(&root, Some(&canvas)).expect("root Child");
    root
}

/// Builds the `shapes-basic` scene, the Rust counterpart of `ShapesScene.cs` (plan 03-21,
/// LAYT-07): a rounded Rectangle, an Ellipse, a dashed Line with round dash caps, a miter-joined
/// Polyline, a star Polygon filled EvenOdd and Nonzero, a Path from markup with arcs and Beziers,
/// a GeometryGroup Path, a Uniform-stretched Path and a Uniform Ellipse.
pub fn build_shapes_basic() -> Strong<DependencyObject> {
    use uno_element::{
        DoubleCollection, Ellipse, EllipseGeometry, GeometryCollections, GeometryGroup, Line,
        Path, Polygon, Polyline, Rectangle, RectangleGeometry,
    };
    use uno_meta::tables::{
        PROP_GEOMETRYGROUP_FILLRULE, PROP_LINE_X1, PROP_LINE_X2, PROP_LINE_Y1, PROP_LINE_Y2,
        PROP_POLYGON_FILLRULE, PROP_RECTANGLE_RADIUSX, PROP_RECTANGLE_RADIUSY, PROP_SHAPE_FILL,
        PROP_SHAPE_STRETCH, PROP_SHAPE_STROKE, PROP_SHAPE_STROKEDASHARRAY,
        PROP_SHAPE_STROKEDASHCAP, PROP_SHAPE_STROKELINEJOIN, PROP_SHAPE_STROKETHICKNESS,
    };
    use uno_types::{Point, Rect};

    fn paint(shape: &DependencyObject, fill: Option<u32>, stroke: Option<(u32, f64)>) {
        if let Some(fill) = fill {
            shape
                .set_value(PropertyIndex(PROP_SHAPE_FILL), Value::Object(solid(fill)))
                .expect("Fill");
        }
        if let Some((stroke, thickness)) = stroke {
            shape
                .set_value(PropertyIndex(PROP_SHAPE_STROKE), Value::Object(solid(stroke)))
                .expect("Stroke");
            set_f64(shape, PROP_SHAPE_STROKETHICKNESS, thickness);
        }
    }

    fn place(canvas: &Strong<DependencyObject>, shape: &Strong<DependencyObject>, left: f64, top: f64) {
        set_f64(shape, PROP_CANVAS_LEFT, left);
        set_f64(shape, PROP_CANVAS_TOP, top);
        append_child(canvas, shape);
    }

    fn add_points(collection: &DependencyObject, points: &[(f64, f64)]) {
        for &(x, y) in points {
            GeometryCollections::append(collection, Value::Struct(StructValue::Point(Point { x, y })))
                .expect("point");
        }
    }

    const STAR: [(f64, f64); 5] = [(20.0, 0.0), (32.0, 38.0), (0.0, 14.0), (40.0, 14.0), (8.0, 38.0)];

    let canvas = Canvas::create();

    let rect = Rectangle::create();
    set_f64(&rect, PROP_FRAMEWORKELEMENT_WIDTH, 60.0);
    set_f64(&rect, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    set_f64(&rect, PROP_RECTANGLE_RADIUSX, 8.0);
    set_f64(&rect, PROP_RECTANGLE_RADIUSY, 8.0);
    paint(&rect, Some(0xFF66_BB6A), Some((0xFF1B_5E20, 3.0)));
    place(&canvas, &rect, 8.0, 8.0);

    let ellipse = Ellipse::create();
    set_f64(&ellipse, PROP_FRAMEWORKELEMENT_WIDTH, 60.0);
    set_f64(&ellipse, PROP_FRAMEWORKELEMENT_HEIGHT, 40.0);
    paint(&ellipse, Some(0xFF42_A5F5), Some((0xFF0D_47A1, 2.0)));
    place(&canvas, &ellipse, 76.0, 8.0);

    let line = Line::create();
    set_f64(&line, PROP_LINE_X1, 4.0);
    set_f64(&line, PROP_LINE_Y1, 6.0);
    set_f64(&line, PROP_LINE_X2, 104.0);
    set_f64(&line, PROP_LINE_Y2, 6.0);
    paint(&line, None, Some((0xFF21_2121, 4.0)));
    line.set_value(
        PropertyIndex(PROP_SHAPE_STROKEDASHARRAY),
        Value::Object(DoubleCollection::from_values(&[2.0, 1.5])),
    )
    .expect("StrokeDashArray");
    set_enum(&line, PROP_SHAPE_STROKEDASHCAP, 2);
    place(&canvas, &line, 144.0, 8.0);

    let polyline = Polyline::create();
    add_points(
        &Polyline::points(&polyline).expect("points"),
        &[(2.0, 34.0), (18.0, 4.0), (34.0, 34.0), (50.0, 4.0), (66.0, 34.0)],
    );
    paint(&polyline, None, Some((0xFFE5_3935, 4.0)));
    set_enum(&polyline, PROP_SHAPE_STROKELINEJOIN, 0);
    place(&canvas, &polyline, 144.0, 22.0);

    for (rule, left) in [(0, 8.0), (1, 56.0)] {
        let polygon = Polygon::create();
        add_points(&Polygon::points(&polygon).expect("points"), &STAR);
        paint(&polygon, Some(0xFF8E_24AA), None);
        set_enum(&polygon, PROP_POLYGON_FILLRULE, rule);
        place(&canvas, &polygon, left, 60.0);
    }

    let markup = Path::create();
    Path::set_data_markup(&markup, "M0,20 A20,20 0 0 1 40,20 C40,44 64,44 64,20 Q52,0 40,8 L40,36 Z")
        .expect("markup");
    paint(&markup, Some(0xFFFF_A726), Some((0xFFE6_5100, 2.0)));
    place(&canvas, &markup, 104.0, 62.0);

    let group = GeometryGroup::create();
    set_enum(&group, PROP_GEOMETRYGROUP_FILLRULE, 0);
    let children = GeometryGroup::children(&group).expect("children");
    for center in [20.0, 40.0] {
        let circle = EllipseGeometry::with(Point { x: center, y: 20.0 }, 18.0, 18.0).expect("circle");
        GeometryCollections::append(&children, Value::Object(circle)).expect("child");
    }
    let bar = RectangleGeometry::create();
    RectangleGeometry::set_rect(
        &bar,
        Rect {
            x: 14.0,
            y: 30.0,
            width: 32.0,
            height: 10.0,
        },
    )
    .expect("Rect");
    GeometryCollections::append(&children, Value::Object(bar)).expect("child");
    let group_path = Path::create();
    Path::set_data(&group_path, &group).expect("Data");
    paint(&group_path, Some(0xFF26_A69A), None);
    place(&canvas, &group_path, 184.0, 64.0);

    let uniform = Path::create();
    set_f64(&uniform, PROP_FRAMEWORKELEMENT_WIDTH, 80.0);
    set_f64(&uniform, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    set_enum(&uniform, PROP_SHAPE_STRETCH, 2);
    Path::set_data_markup(&uniform, "M0,0 L10,0 A5,5 0 0 1 10,10 L0,10 Z").expect("markup");
    paint(&uniform, Some(0xFF5C_6BC0), Some((0xFF1A_237E, 2.0)));
    place(&canvas, &uniform, 8.0, 116.0);

    let ellipse_uniform = Ellipse::create();
    set_f64(&ellipse_uniform, PROP_FRAMEWORKELEMENT_WIDTH, 90.0);
    set_f64(&ellipse_uniform, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    set_enum(&ellipse_uniform, PROP_SHAPE_STRETCH, 2);
    paint(&ellipse_uniform, Some(0xFFFF_EE58), Some((0xFF82_7717, 3.0)));
    place(&canvas, &ellipse_uniform, 100.0, 116.0);

    let root = Border::create();
    root.set_value(
        PropertyIndex(PROP_BORDER_BACKGROUND),
        Value::Object(solid(0xFFFF_FFFF)),
    )
    .expect("root Background");
    Border::set_child(&root, Some(&canvas)).expect("root Child");
    root
}

/// Builds the `images-basic` scene, the Rust counterpart of `ImagesScene.cs` (plan 03-22,
/// LAYT-09): PNG (the DPI-qualified asset, Stretch None), JPEG (Uniform), WebP (UniformToFill) and
/// GIF (Fill) Images, a NineGrid Image, a rounded Border with a Uniform/AlignmentX Left ImageBrush,
/// a Rectangle filled with an UniformToFill ImageBrush and a Uniform tall Image. The sources come
/// from the headless host's default package root (`tests/assets/package`).
pub fn build_images_basic() -> Strong<DependencyObject> {
    use uno_element::{Image, ImageBrush, Rectangle};
    use uno_imaging::BitmapImage;
    use uno_meta::tables::{
        PROP_IMAGEBRUSH_IMAGESOURCE, PROP_IMAGE_NINEGRID, PROP_IMAGE_SOURCE, PROP_IMAGE_STRETCH,
        PROP_PANEL_BACKGROUND, PROP_SHAPE_FILL, PROP_TILEBRUSH_ALIGNMENTX, PROP_TILEBRUSH_STRETCH,
    };

    fn bitmap(uri: &str) -> Strong<DependencyObject> {
        let source = BitmapImage::create();
        BitmapImage::set_uri_source_from_string(&source, Some(uri));
        source
    }

    fn image(uri: &str, stretch: i64, size: Option<(f64, f64)>) -> Strong<DependencyObject> {
        let image = Image::create();
        set_enum(&image, PROP_IMAGE_STRETCH, stretch);
        if let Some((width, height)) = size {
            set_f64(&image, PROP_FRAMEWORKELEMENT_WIDTH, width);
            set_f64(&image, PROP_FRAMEWORKELEMENT_HEIGHT, height);
        }
        image
            .set_value(PropertyIndex(PROP_IMAGE_SOURCE), Value::Object(bitmap(uri)))
            .expect("Source");
        image
    }

    fn brush(uri: &str, stretch: i64, alignment_x: i64) -> Strong<DependencyObject> {
        let brush = ImageBrush::create();
        set_enum(&brush, PROP_TILEBRUSH_STRETCH, stretch);
        set_enum(&brush, PROP_TILEBRUSH_ALIGNMENTX, alignment_x);
        brush
            .set_value(PropertyIndex(PROP_IMAGEBRUSH_IMAGESOURCE), Value::Object(bitmap(uri)))
            .expect("ImageSource");
        brush
    }

    fn place(canvas: &Strong<DependencyObject>, element: &Strong<DependencyObject>, left: f64, top: f64) {
        set_f64(element, PROP_CANVAS_LEFT, left);
        set_f64(element, PROP_CANVAS_TOP, top);
        append_child(canvas, element);
    }

    // Stretch: None 0, Fill 1, Uniform 2, UniformToFill 3; AlignmentX: Left 0, Center 1.
    let canvas = Canvas::create();
    canvas
        .set_value(PropertyIndex(PROP_PANEL_BACKGROUND), Value::Object(solid(0xFFF5_F5F5)))
        .expect("Background");
    place(&canvas, &image("ms-appx:///Assets/uno-overalls.png", 0, None), 8.0, 8.0);
    place(&canvas, &image("ms-appx:///Assets/Formats/uno-overalls.jpg", 2, Some((60.0, 40.0))), 64.0, 8.0);
    place(&canvas, &image("ms-appx:///Assets/Formats/uno-overalls.webp", 3, Some((60.0, 40.0))), 130.0, 8.0);
    place(&canvas, &image("ms-appx:///Assets/Formats/uno-overalls.gif", 1, Some((60.0, 40.0))), 196.0, 8.0);

    let nine_grid = image("ms-appx:///Assets/test_image_100_150.png", 1, Some((80.0, 50.0)));
    nine_grid
        .set_value(PropertyIndex(PROP_IMAGE_NINEGRID), Value::Struct(StructValue::Thickness(thickness(10.0))))
        .expect("NineGrid");
    place(&canvas, &nine_grid, 8.0, 60.0);

    let border = Border::create();
    set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, 120.0);
    set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    border
        .set_value(
            PropertyIndex(PROP_BORDER_CORNERRADIUS),
            Value::Struct(StructValue::CornerRadius(CornerRadius {
                top_left: 6.0,
                top_right: 6.0,
                bottom_right: 6.0,
                bottom_left: 6.0,
            })),
        )
        .expect("CornerRadius");
    border
        .set_value(
            PropertyIndex(PROP_BORDER_BACKGROUND),
            Value::Object(brush("ms-appx:///Assets/colored-ellipse.jpg", 2, 0)),
        )
        .expect("Background");
    place(&canvas, &border, 100.0, 60.0);

    let rectangle = Rectangle::create();
    set_f64(&rectangle, PROP_FRAMEWORKELEMENT_WIDTH, 90.0);
    set_f64(&rectangle, PROP_FRAMEWORKELEMENT_HEIGHT, 50.0);
    rectangle
        .set_value(
            PropertyIndex(PROP_SHAPE_FILL),
            Value::Object(brush("ms-appx:///Assets/colored-ellipse.jpg", 3, 1)),
        )
        .expect("Fill");
    place(&canvas, &rectangle, 8.0, 120.0);

    place(&canvas, &image("ms-appx:///Assets/test_image_100_150.png", 2, Some((60.0, 50.0))), 110.0, 120.0);
    canvas
}

/// Builds the `acrylic-basic` scene, the Rust counterpart of `AcrylicScene.cs` (plan 08-25,
/// CTRL-03): four coloured stripes behind two AcrylicBrush Borders — a light tint on the
/// opacity-modifier path and the Fluent dark in-app values with TintLuminosityOpacity set.
pub fn build_acrylic_basic() -> Strong<DependencyObject> {
    use uno_element::{AcrylicBrush, XamlCompositionBrushBase};

    fn argb(value: u32) -> Color {
        Color {
            a: (value >> 24) as u8,
            r: (value >> 16) as u8,
            g: (value >> 8) as u8,
            b: value as u8,
        }
    }

    fn boxed(
        left: f64,
        top: f64,
        width: f64,
        height: f64,
        background: Strong<DependencyObject>,
    ) -> Strong<DependencyObject> {
        let border = Border::create();
        set_f64(&border, PROP_FRAMEWORKELEMENT_WIDTH, width);
        set_f64(&border, PROP_FRAMEWORKELEMENT_HEIGHT, height);
        border
            .set_value(
                PropertyIndex(PROP_BORDER_BACKGROUND),
                Value::Object(background),
            )
            .expect("Background");
        set_f64(&border, PROP_CANVAS_LEFT, left);
        set_f64(&border, PROP_CANVAS_TOP, top);
        border
    }

    fn acrylic(
        tint: u32,
        tint_opacity: f64,
        luminosity: Option<f64>,
        fallback: u32,
    ) -> Strong<DependencyObject> {
        let brush = AcrylicBrush::create();
        AcrylicBrush::set_tint_color(&brush, argb(tint)).expect("TintColor");
        AcrylicBrush::set_tint_opacity(&brush, tint_opacity).expect("TintOpacity");
        AcrylicBrush::set_tint_luminosity_opacity(&brush, luminosity)
            .expect("TintLuminosityOpacity");
        XamlCompositionBrushBase::set_fallback_color(&brush, argb(fallback))
            .expect("FallbackColor");
        brush
    }

    let canvas = Canvas::create();
    for (index, stripe) in [0xFFE5_3935, 0xFF43_A047, 0xFF1E_88E5, 0xFFFF_C107]
        .into_iter()
        .enumerate()
    {
        append_child(
            &canvas,
            &boxed(55.0 * index as f64, 0.0, 55.0, 120.0, solid(stripe)),
        );
    }
    append_child(
        &canvas,
        &boxed(
            10.0,
            10.0,
            95.0,
            100.0,
            acrylic(0xFFFF_FFFF, 0.6, None, 0xFFF9_F9F9),
        ),
    );
    append_child(
        &canvas,
        &boxed(
            115.0,
            10.0,
            95.0,
            100.0,
            acrylic(0xFF2C_2C2C, 0.15, Some(0.96), 0xFF2C_2C2C),
        ),
    );

    let root = Border::create();
    root.set_value(
        PropertyIndex(PROP_BORDER_BACKGROUND),
        Value::Object(solid(0xFFFF_FFFF)),
    )
    .expect("root Background");
    Border::set_child(&root, Some(&canvas)).expect("root Child");
    root
}
