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
